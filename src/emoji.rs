//! Read-only alias and sprite indexes, sorted by UTF-8 key at build time.
struct Table {
    data: &'static str,
    index: &'static [u8],
}
static KEYS: Table = Table {
    data: include_str!("../data/emoji-keys.tsv"),
    index: include_bytes!(concat!(env!("OUT_DIR"), "/emoji-keys.bin")),
};
static ICONS: Table = Table {
    data: include_str!("../data/emoji-icons.tsv"),
    index: include_bytes!(concat!(env!("OUT_DIR"), "/emoji-icons.bin")),
};
#[cfg(any(windows, test))]
use crate::resources::Resources;

impl Table {
    fn len(&self) -> usize {
        self.index.len() / 4 - 1
    }
    fn row(&self, i: usize) -> (&'static str, &'static str) {
        let at = |i: usize| {
            u32::from_le_bytes(self.index[i * 4..i * 4 + 4].try_into().unwrap()) as usize
        };
        self.data[at(i)..at(i + 1)]
            .trim_end()
            .split_once('\t')
            .unwrap()
    }
    fn lower_bound(&self, key: &str) -> usize {
        let (mut lo, mut hi) = (0, self.len());
        while lo < hi {
            let mid = (hi + lo) / 2;
            if self.row(mid).0 < key {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        lo
    }
    fn get(&self, key: &str) -> Option<&'static str> {
        let i = self.lower_bound(key);
        if i == self.len() {
            return None;
        }
        let (name, value) = self.row(i);
        (name == key).then_some(value)
    }
}
pub fn lookup(name: &str) -> Option<&'static str> {
    KEYS.get(name)
}
pub fn possible(prefix: &str) -> bool {
    let i = KEYS.lower_bound(prefix);
    i < KEYS.len() && KEYS.row(i).0.starts_with(prefix)
}
pub fn is_symbol(text: &str) -> bool {
    !text.is_ascii() && ICONS.get(text).is_some()
}
#[cfg(any(windows, test))]
pub fn image<'a>(resources: &'a Resources, text: &str) -> Option<&'a [u8]> {
    if text.is_ascii() {
        return None;
    }
    let (start, len) = ICONS.get(text)?.split_once(':')?;
    let start = start.parse::<usize>().ok()?;
    resources
        .icons()
        .get(start..start + len.parse::<usize>().ok()?)
}
// Resample the bundled 72px artwork into premultiplied BGRA at the
// system font height. The popup keeps the most recent results per DPI.
#[cfg(any(windows, test))]
pub fn downsample(png: &[u8], size: usize) -> Option<Vec<u32>> {
    if size == 0 || size > 256 {
        return None;
    }
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png));
    decoder.set_transformations(
        png::Transformations::ALPHA | png::Transformations::normalize_to_color8(),
    );
    let mut reader = decoder.read_info().ok()?;
    let mut pixels = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut pixels).ok()?;
    if (info.width, info.height, info.color_type) != (72, 72, png::ColorType::Rgba) {
        return None;
    }
    let mut dest = Vec::with_capacity(size * size);
    let span = |i: usize| {
        let first = 72 * i / size;
        first..(72 * (i + 1) / size).max(first + 1)
    };
    for y in 0..size {
        for x in 0..size {
            let (mut a, mut r, mut g, mut b) = (0u32, 0u32, 0u32, 0u32);
            for sy in span(y) {
                for sx in span(x) {
                    let pos = 4 * (72 * sy + sx);
                    let alpha = pixels[pos + 3] as u32;
                    a += alpha;
                    r += pixels[pos] as u32 * alpha;
                    g += pixels[pos + 1] as u32 * alpha;
                    b += pixels[pos + 2] as u32 * alpha;
                }
            }
            let n = (span(y).len() * span(x).len()) as u32;
            let den = n * 255;
            dest.push(((a / n) << 24) | ((r / den) << 16) | ((g / den) << 8) | (b / den));
        }
    }
    Some(dest)
}
#[test]
fn full_index_has_artwork() {
    assert!(KEYS.len() > 12000 && ICONS.len() > 3900);
    let mut reachable = std::collections::HashSet::new();
    for i in 0..KEYS.len() {
        let (name, symbol) = KEYS.row(i);
        reachable.insert(symbol);
        assert_eq!(lookup(name), Some(symbol));
        assert!(
            image(&Resources::default(), symbol)
                .unwrap()
                .starts_with(b"\x89PNG"),
            "{name}"
        );
    }
    assert_eq!(reachable.len(), ICONS.len());
}
#[test]
fn color_and_transparency() {
    for s in ["🇺🇸", "🇨🇳", "🍎", "❤️", "👋", "🐱", "👨‍👩‍👧‍👦"]
    {
        let icon = downsample(image(&Resources::default(), s).unwrap(), 24).unwrap();
        assert!(icon.iter().any(|p| p >> 24 < 255), "{s}");
        assert!(
            icon.iter()
                .any(|p| p >> 24 == 255 && (p & 255) != ((p >> 16) & 255))
        );
    }
}

#[test]
#[cfg_attr(
    debug_assertions,
    ignore = "decode the complete artwork set in a release build"
)]
fn all_emoji_decode() {
    for i in 0..ICONS.len() {
        let (s, _) = ICONS.row(i);
        assert!(
            downsample(image(&Resources::default(), s).unwrap(), 20).is_some(),
            "{s}"
        );
    }
}
