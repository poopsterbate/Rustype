// Run from the project root after obtaining the source data in data/EMOJI.md.
// Only the compact index and unmodified PNGs ship with the IME.
import fs from "node:fs";
const read = p => fs.readFileSync("artifacts/" + p, "utf8");
const normalize = s => s.replaceAll("\ufe0f", "");
const assets = "artifacts/twemoji-17.0.3/assets/72x72/";
const sprites = new Map(fs.readdirSync(assets).filter(p=>p.endsWith(".png")).map(p => [
    normalize(String.fromCodePoint(...p.slice(0,-4).split("-").map(v=>parseInt(v,16)))), p
]));
const glyphs = new Map(), keys = new Map(), icons = new Map(), images = [];
let offset = 0;
for(const line of read("emoji-test17.txt").split(/\r?\n/)) {
    const parsed = line.match(/^([0-9A-F ]+)\s*;\s*fully-qualified\s*#/);
    if(!parsed) continue;
    const glyph = String.fromCodePoint(...parsed[1].trim().split(" ").map(v=>parseInt(v,16)));
    const file = sprites.get(normalize(glyph));
    if (!file) throw Error("Missing Twemoji graphic for " + glyph);
    const image = fs.readFileSync(assets + file);
    glyphs.set(normalize(glyph), glyph);
    icons.set(glyph, offset + ":" + image.length);
    images.push(image);
    offset += image.length;
}
function add(alias, symbol) {
    const icon = glyphs.get(normalize(symbol));
    if (!icon || keys.has(alias) || !/^(?:[a-z]{2,80}|[\u3400-\u9fff]{1,16})$/.test(alias)) return;
    keys.set(alias, icon);
}
for (const [key, symbol] of Object.entries({
    usa:"🇺🇸", america:"🇺🇸", us:"🇺🇸", uk:"🇬🇧", china:"🇨🇳", prc:"🇨🇳", japan:"🇯🇵",
    hello:"👋", bye:"👋", world:"🌍", heart:"❤️", love:"❤️", happy:"😄", smile:"😊",
    laugh:"😂", lol:"😂", sad:"😢", cry:"😭", angry:"😡", fire:"🔥", cool:"😎",
    yes:"✅", ok:"👌", like:"👍", thanks:"🙏", thankyou:"🙏", please:"🙏",
    party:"🎉", birthday:"🎂", cake:"🎂", coffee:"☕", tea:"🍵", apple:"🍎", dog:"🐶",
    cat:"🐱", sun:"☀️", moon:"🌙", star:"⭐", flower:"🌸", rose:"🌹", car:"🚗", plane:"✈️",
    money:"💰", rocket:"🚀", check:"✅", wow:"😮", skull:"💀", clap:"👏", couplekiss:"💏",
    美国:"🇺🇸", 美国国旗:"🇺🇸", 中国国旗:"🇨🇳", 国旗:"🇨🇳", 笑脸:"😊", 哈哈哈:"😂", 点赞:"👍",
})) add(key,symbol);
for (const row of fs.readFileSync("data/emoji.txt","utf8").split(/\r?\n/)) {
    const [key, ...options] = row.split(/\s+/);
    for(const glyph of options) add(key, glyph);
}
const synonyms = new Map();
for(const lang of ["", "zh-"]) {
    const data = {
        ...JSON.parse(read(lang + "annotations.json")).annotations.annotations,
        ...JSON.parse(read(lang + "derived.json")).annotationsDerived.annotations
    };
    for(const [raw, annotation] of Object.entries(data)) {
        const glyph = glyphs.get(normalize(raw));
        if(!glyph) continue;
        const name = annotation.tts?.[0] || "";
        const key = lang ? name.replace(/[^\u3400-\u9fff]/g,"") :
            name.toLowerCase().replace(/^flag: /,"").replace(/[^a-z]/g,"");
        add(key, glyph);
        if(!lang && name.startsWith("flag: ")) add(key + "flag", glyph);
        if(lang || /[\u{1F3FB}-\u{1F3FF}]/u.test(glyph)) continue;
        for(const alias of annotation.default || []) {
            if(!/^[a-z]{3,20}$/.test(alias) || alias === "test") continue;
            const list = synonyms.get(alias) || new Set();
            list.add(glyph);
            synonyms.set(alias,list);
        }
    }
}
for(const [key, list] of synonyms) if(list.size === 1) add(key,[...list][0]);
function writeIndex(name, entries) {
    const rows = [...entries].map(([k,v]) => Buffer.from(k + "\t" + v + "\n")).sort(Buffer.compare);
    fs.writeFileSync("data/" + name + ".tsv", Buffer.concat(rows));
}
const reachable = new Set(keys.values());
for(const emoji of icons.keys()) {
    if(!reachable.has(emoji)) throw Error("Missing keyword for " + emoji);
}
writeIndex("emoji-keys", keys);
writeIndex("emoji-icons", icons);
fs.writeFileSync("data/emoji.pngs", Buffer.concat(images));
console.log(keys.size, "names,", icons.size, "emoji,", offset, "bytes");
