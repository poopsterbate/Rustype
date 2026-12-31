"""Assemble both native app bundles and localized Installer resources."""
import base64
import html
import plistlib
import shutil
import struct
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

work=Path(sys.argv[1])
version=sys.argv[2]
ime=work/"payload/Library/Input Methods/Rustype.app/Contents"
settings=work/"payload/Applications/Rustype Settings.app/Contents"
languages=["en","zh-Hans","zh-Hant"]
input_id="io.github.poopsterbate.inputmethod.Rustype"
for app,identifier,exe in [(ime,input_id,"Rustype"),(settings,"io.github.poopsterbate.Rustype.Settings","Rustype Settings")]:
    (app/"MacOS").mkdir(parents=True,exist_ok=True)
    r=app/"Resources"
    r.mkdir(exist_ok=True)
    p=dict(CFBundleName=exe,CFBundleDisplayName=exe,CFBundleExecutable=exe,CFBundleIdentifier=identifier,
           CFBundleVersion=version,CFBundleShortVersionString=version,CFBundlePackageType="APPL",
           CFBundleDevelopmentRegion="en",CFBundleLocalizations=languages,CFBundleInfoDictionaryVersion="6.0",
           CFBundleIconFile="Rustype.icns",NSHighResolutionCapable=True,NSPrincipalClass="NSApplication",
           LSMinimumSystemVersion="13.0")
    if app==ime:
        p.update(LSBackgroundOnly=True,InputMethodConnectionName=identifier+"_Connection",
                 InputMethodServerControllerClass="RustypeController",
                 tsInputMethodCharacterRepertoireKey=["zh-Hans","zh-Hant"],
                 tsInputMethodIconFileKey="Menu.tiff",tsInputMethodIsTemplate=True,
                 TISIntendedLanguage="zh-Hans",TISInputSourceID=identifier,
                 tsInputMethodPaletteIconFileKey="Menu.tiff")
    for i,lang in enumerate(languages):
        loc=r/(lang+".lproj")
        loc.mkdir(exist_ok=True)
        title="Rustype 全拼" if app==ime else ["Rustype Settings","Rustype 设置","Rustype 設定"][i]
        (loc/"InfoPlist.strings").write_text(f'"CFBundleDisplayName" = "{title}";\n"CFBundleName" = "{title}";\n',encoding="utf-8")
    (app/"Info.plist").write_bytes(plistlib.dumps(p))
    shutil.copy("locales/ui.tsv",r)
    shutil.copy(work/"Rustype.icns",r)
shutil.copy(work/"Menu.tiff",ime/"Resources")
shutil.copy(work/"Rustype.iconset/icon_128x128.png",settings/"Resources/About.png")
for name in ["LICENSE","ENGLISH.md","CC-BY-SA-4.0.txt","EMOJI.md","UNICODE-LICENSE.txt","TWEMOJI-LICENSE.txt"]:
    shutil.copy(Path("data")/name,ime/"Resources")

# SecKey takes a PKCS #1 public key. The build has no private key.
def tlv(tag,data):
    n=len(data)
    size=bytes([n]) if n<128 else b"\x82"+struct.pack(">H",n)
    return bytes([tag])+size+data

def integer(b):
    return tlv(2,(b"\x00" if b[0]>=128 else b"")+b)

key=ET.parse("desktop/publisher.xml")
public=tlv(48,b"".join(integer(base64.b64decode(key.findtext(part))) for part in ["Modulus","Exponent"]))
(settings/"Resources/publisher.der").write_bytes(public)
helper=work/"payload/Library/Application Support/Rustype"
helper.mkdir(parents=True,exist_ok=True)
(helper/"publisher.der").write_bytes(public)
jobs=work/"payload/Library/LaunchDaemons"
jobs.mkdir(parents=True,exist_ok=True)
label="io.github.poopsterbate.Rustype.Updater"
(jobs/(label+".plist")).write_bytes(plistlib.dumps(dict(Label=label,
    ProgramArguments=["/Library/Application Support/Rustype/Updater"],
    StartInterval=900,ProcessType="Background",LowPriorityIO=True)))

for i,lang in enumerate(languages):
    folder=work/"localized"/(lang+".lproj")
    folder.mkdir(parents=True,exist_ok=True)
    welcome=["Install Rustype","安装 Rustype","安裝 Rustype"][i]
    detail=[
        "Type Simplified or Traditional Chinese using full Pinyin. This package installs Rustype in Input Methods and Rustype Settings in Applications. Existing keyboards stay available. Signed updates install automatically. Turn this off in Rustype Settings → Updates.",
        "用全拼输入简体或繁体中文。安装程序将添加 Rustype 输入法，并在「应用程序」中安装 Rustype 设置。现有键盘会保留。默认自动安装已签名的更新，可在「Rustype 设置 → 更新」中关闭。",
        "用全拼輸入簡體或繁體中文。安裝程式將加入 Rustype 輸入法，並在「應用程式」中安裝 Rustype 設定。現有鍵盤會保留。預設自動安裝已簽署的更新，可在「Rustype 設定 → 更新」中關閉。"][i]
    finish=["Start typing","开始输入","開始輸入"][i]
    steps=[
        "Open Rustype Settings in Applications. Quick setup covers appearance, typing and offline translations. Open System Settings → Keyboard → Text Input → Edit → +. Add Rustype under Chinese, Simplified. If it is missing after first installation, sign out and back in. Compatible updates apply between words. Upgrading from 1.2.7 or earlier? Switch to a different keyboard, reopen Rustype Settings → Updates and click Reload input method if shown. Select Rustype in the input menu and type nihao followed by Space.",
        "打开「应用程序」中的 Rustype 设置，通过快速设置调整外观、输入和离线翻译。前往「系统设置 → 键盘 → 文本输入 → 编辑 → +」，在简体中文下添加 Rustype。首次安装后若未显示，请注销后重新登录。兼容的更新会在当前词输入完毕后生效。从 1.2.7 或更早版本升级时，请先切换到其他键盘，重新打开「Rustype 设置 → 更新」，如果有「重新加载输入法」按钮，请点击它。从输入法菜单选择 Rustype，输入 nihao 并按空格。",
        "開啟「應用程式」中的 Rustype 設定，在快速設定中調整外觀、輸入和離線翻譯。前往「系統設定 → 鍵盤 → 文字輸入 → 編輯 → +」，在簡體中文下加入 Rustype。首次安裝後若未顯示，請登出後重新登入。相容的更新會在目前的詞輸入完畢後生效。從 1.2.7 或更早版本升級時，請先切換到其他鍵盤，重新開啟「Rustype 設定 → 更新」，若有「重新載入輸入法」按鈕，請按一下。從輸入法選單選擇 Rustype，輸入 nihao 並按空白鍵。"][i]
    for filename,title,body in [("Welcome",welcome,detail),("Finish",finish,steps)]:
        (folder/(filename+".html")).write_text('<html><head><meta charset="utf-8"><style>body{font:14px -apple-system;padding:12px;line-height:1.5}</style></head><body><h2>'+html.escape(title)+'</h2><p>'+html.escape(body)+'</p></body></html>',encoding="utf-8")
