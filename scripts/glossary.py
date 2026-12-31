"""Build data/glossary.tsv from an offline CC-CEDICT UTF-8 .gz export.
Run from the repo root with python scripts/glossary.py path/to/cedict.gz
"""
import gzip
from pathlib import Path
import re
import sys
import unicodedata

marks = dict(a="āáǎà", e="ēéěè", i="īíǐì", o="ōóǒò", u="ūúǔù", v="ǖǘǚǜ")
def marked(syl):
    base, tone = syl[:-1], int(syl[-1])
    if tone == 5:
        return base.replace("v", "ü")
    # a and e take priority, then the o of ou, then the last vowel.
    for v in "aeo":
        if v in base:
            return base.replace(v, marks[v][tone-1], 1).replace("v","ü")
    for v in reversed(base):
        if v in marks:
            return base.replace(v, marks[v][tone-1], 1).replace("v","ü")
    return base

def meanings(definitions):
    for sense in definitions.strip("/").split("/"):
        if not sense or sense.startswith(("CL:", "also written ", "variant of ", "see ", "used in ", "old variant")):
            continue
        slang = "slang" in sense[:90].lower()
        sense = sense.removeprefix("(bound form) ")
        sense = re.sub(r"\s*\[[^\]]+\]", "", sense).strip()
        sense = re.sub(r"\s*\([^()]*[\u3400-\u9fff][^()]*\)", "", sense).strip()
        sense = re.sub(r"^(?:\([^()]+\)\s*)+(?=[a-zA-Z])", "", sense)
        if re.fullmatch(r"\((?:neologism|slang|coll\.|Internet slang|abbr\.|old|archaic)[^()]*\)",sense):
            continue
        if not sense or any(ord(ch)>0x2fff for ch in sense):
            continue
        yield ('(slang) ' if slang else '') + sense

# Common ambiguous glosses where a literal reverse index picks the wrong sense.
preferred = dict(hello="你好", hi="你好", world="世界", number="数字", love="爱", china="中国",
    english="英语", chinese="中文", water="水", book="书", apple="苹果", computer="电脑",
    test="测试", good="好", friend="朋友", name="名字", work="工作", city="城市", house="房子",
    happy="开心", time="时间", people="人们", place="地方", food="食物", home="家", school="学校",
    money="钱", language="语言", phone="电话", mobile="手机", keyboard="键盘", input="输入",
    bank="银行", thank="感谢", thanks="谢谢", tomorrow="明天", yesterday="昨天", today="今天",
    beautiful="美丽", correct="正确", settings="设置", icon="图标", update="更新", example="例子",
    afternoon="下午", morning="早上", night="晚上", evening="晚上", sorry="对不起", please="请",
    message="消息", friends="朋友", welcome="欢迎", word="单词", words="单词", dictionary="词典",
    help="帮助", flower="花", person="人", student="学生", teacher="老师", university="大学",
    password="密码", wrong="错误", question="问题", answer="回答",
    company="公司", music="音乐", drink="喝", buy="买", car="汽车", birthday="生日",
    day="天", year="年", thankyou="谢谢", right="右", left="左", light="光", white="白色")
plain = {"杭州hangzhou":"Hangzhou", "北京beijing":"Beijing", "上海shanghai":"Shanghai", "广州guangzhou":"Guangzhou",
         "杭州东站hangzhoudongzhan":"Hangzhou East Station", "深圳shenzhen":"Shenzhen", "浙江zhejiang":"Zhejiang",
         "你ni":"you", "他ta":"he; him", "她ta":"she; her", "手机shouji":"mobile phone", "人ren":"person; people",
         "我们women":"we; us", "们men":"plural marker", "你好nihao":"hello; hi", "时间shijian":"time", "输入shuru":"to enter; input",
         "创chuang":"to create; to start", "上shang":"up; above; on", "下xia":"down; below", "大da":"big; large", "是shi":"to be; correct", "事shi":"matter; thing; affair", "好hao":"good; fine",
         "行xing":"to walk; OK", "试shi":"to try; to test", "室shi":"room; chamber",
         "神经病shenjingbing":"mental disorder", "数字shuzi":"number; digit", "爱ai":"to love; love",
         "的de":"possessive particle", "中zhong":"middle; in; China"}
frequency = {}
for name in ("8105", "base"):
    for line in Path(f"data/{name}.dict.yaml").read_text(encoding="utf8").splitlines():
        fields=line.split("\t")
        if len(fields)>=3 and fields[2].isdigit():
            frequency[fields[0]]=max(frequency.get(fields[0],0),int(fields[2]))
words={}
with gzip.open(sys.argv[1], "rt", encoding="utf8") as f:
    for line in f:
        match=re.fullmatch(r"\S+ ([\u3400-\u9fff]+) \[([^\]]+)\] /(.*)/", line.strip())
        if not match:
            continue
        word,roman,definition=match.groups()
        syls=roman.lower().replace("u:", "v").split()
        if len(syls)!=len(word) or any(not re.fullmatch(r"[a-z]+[1-5]",s) for s in syls):
            continue
        key=word+"".join(s[:-1] for s in syls)
        if word=="创" and roman!="chuang4":
            continue
        senses=list(meanings(definition))
        tones=" ".join(map(marked,syls))
        # Prefer ordinary words to surnames and neutral particles to rare readings.
        priority=(not senses, definition.startswith("surname "), roman[0].isupper(),
                  len(word)==1 and key not in ("的de","了le","子zi","吗ma","们men","吧ba","呢ne") and roman.endswith("5"))
        if key not in words or priority<words[key][0]:
            words[key]=(priority,word,tones,senses)

reverse={}
rows={}
for key,(_,word,tones,senses) in words.items():
    # Keep each sense independent. In particular, do not let a long literal
    # definition push a later colloquial meaning out of the dictionary.
    pages=[]
    for sense in senses:
        if len(sense)>48:
            sense=sense.split("; ")[0]
        if len(sense)>62:
            sense=sense[:60].rsplit(" ",1)[0]+"…"
        if sense not in pages:
            pages.append(sense)
        if len(pages)==5:
            break
    if key in plain:
        pages=[plain[key]]
    rows[key]=[(tones,s) for s in pages or ["-"]]
    for n,sense in enumerate(senses[:5]):
        for bit in sense.lower().split("; "):
            en=re.sub(r"\s*\([^()]*\)", "", bit).strip().removeprefix("to ")
            if not re.fullmatch("[a-z]{2,25}",en):
                continue
            rank=(n==0,frequency.get(word,0),-n,-len(word))
            reverse.setdefault(en,[]).append((rank,tones,word))
rows["杭州东站hangzhoudongzhan"]=[("háng zhōu dōng zhàn","Hangzhou East Station")]
# Only keep headwords reachable from the installed dictionaries.
allowed=set()
for name in ("8105","base","ext","places"):
    with Path(f"data/{name}.dict.yaml").open(encoding="utf8") as f:
        for l in f:
            fields=l.split("\t")
            if len(fields)>=3:
                allowed.add(fields[0]+fields[1].replace(" ",""))
rows={k:v for k,v in rows.items() if k in allowed}
english=set(Path("data/english-extra.txt").read_text(encoding="utf8").splitlines())
english.update(l.split()[0] for l in Path("data/en_50k.txt").read_text(encoding="utf8").splitlines()[:20000])
preferred_readings={}
for key,values in rows.items():
    word=key.rstrip("abcdefghijklmnopqrstuvwxyz")
    if word in preferred.values():
        preferred_readings.setdefault(word,values[0][0])
for en,matches in reverse.items():
    if en not in english or en=="the":
        continue
    # A reverse index is noisy. Require a frequent exact first sense for
    # extra translations, and skip duplicate spellings of the same word.
    pages=[]
    for rank,tones,word in sorted(matches,key=lambda item:item[0],reverse=True):
        if pages and (not rank[0] or rank[1]<5000 or len(word)<2):
            continue
        if word not in (p[1] for p in pages):
            pages.append((tones,word))
        if len(pages)==3:
            break
    rows[en]=pages

for en,word in preferred.items():
    if word in preferred_readings and en in english:
        rows[en]=[(preferred_readings[word],word)]

# Editorial overrides take precedence over automatic reverse matches.
edited={}
for line in Path("scripts/meanings.tsv").read_text(encoding="utf8").splitlines():
    if line.startswith("#") or not line:
        continue
    word,tones,glosses=line.split("\t")
    key=word
    if not word.isascii():
        code=unicodedata.normalize("NFD",tones).replace("u\u0308","v")
        key+="".join(ch for ch in code if ch.isalpha())
        assert key in allowed,key
    for gloss in glosses.split("|"):
        assert gloss and (tones,gloss) not in edited.get(key,[])
        edited.setdefault(key,[]).append((tones,gloss))
rows.update(edited)
assert rows["number"][0]==("shù zì","数字")
assert rows["你好nihao"][0][0]=="nǐ hǎo"
assert rows["银行yinhang"][0][0]=="yín háng"
assert rows["绿lv"][0][0]=="lǜ"
with Path("data/glossary.tsv").open("w",encoding="utf8",newline="\n") as f:
    for key,pages in sorted(rows.items()):
        for tones,gloss in pages:
            f.write(f"{key}\t{tones}\t{gloss}\n")
print(f"{len(rows)} keys, {sum(len(p) for p in rows.values())} records, "
      f"{sum(len(p)>1 for p in rows.values())} with alternatives")
