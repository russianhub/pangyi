#!/usr/bin/env python3
"""从仓库里已有的可再分发词典整理词书。不读取、不写出教材词表。

读 ime/src/dict.tsv、data/gloss-overrides.tsv、dictionaries/*.tsv。
写出 wordbooks/*.tsv 和 wordbooks/manifest.json。
俄语优先用手写覆盖，其次用词典里带西里尔字母的释义，只留前两个义项。
词典没有的短语才用本文件里的原创行。
"""

from __future__ import annotations

import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DICT = ROOT / "ime" / "src" / "dict.tsv"
OVERRIDES = ROOT / "data" / "gloss-overrides.tsv"
OUT = ROOT / "wordbooks"

SRC_RANK = {
    "manual": 0,
    "rw": 1,
    "pint": 2,
    "": 3,
    "freedict": 4,
    "wikdict": 5,
}
BAD_SRC = {"unihan", "english", "pivot", "pivot-ext", "nogloss"}

# 词典没有这条、或词典释义不可用时才用。俄语是本文件原创。
ORIGINAL = {
    "你好": ("nihao", "здра́вствуйте"),
    "谢谢": ("xiexie", "спаси́бо"),
    "再见": ("zaijian", "до свида́ния"),
    "对不起": ("duibuqi", "извини́те"),
    "我们": ("women", "мы"),
    "没有": ("meiyou", "нет"),
    "今天": ("jintian", "сего́дня"),
    "明天": ("mingtian", "за́втра"),
    "昨天": ("zuotian", "вчера́"),
    "现在": ("xianzai", "сейча́с"),
    "早上": ("zaoshang", "у́тро"),
    "晚上": ("wanshang", "ве́чер"),
    "名字": ("mingzi", "и́мя"),
    "俄罗斯": ("eluosi", "Росси́я"),
    "汉语": ("hanyu", "кита́йский язы́к"),
    "俄语": ("eyu", "ру́сский язы́к"),
    "哪里": ("nali", "где"),
    "什么": ("shenme", "что"),
    "多少": ("duoshao", "ско́лько"),
    "出租车": ("chuzuche", "такси́"),
    "左边": ("zuobian", "ле́вая сторона́"),
    "右边": ("youbian", "пра́вая сторона́"),
    "便宜": ("pianyi", "дешёвый"),
    "红色": ("hongse", "кра́сный"),
    "蓝色": ("lanse", "си́ний"),
    "白色": ("baise", "бе́лый"),
    "黑色": ("heise", "чёрный"),
    "起床": ("qichuang", "встава́ть"),
    "睡觉": ("shuijiao", "спа́ть"),
    "洗澡": ("xizao", "принима́ть душ"),
    "手机": ("shouji", "моби́льный телефо́н"),
    "一起": ("yiqi", "вме́сте"),
    "因为": ("yinwei", "потому́ что"),
    "所以": ("suoyi", "поэ́тому"),
    "但是": ("danshi", "но"),
    "可以": ("keyi", "мо́жно"),
    "需要": ("xuyao", "ну́жно"),
    "觉得": ("juede", "счита́ть"),
    "虽然": ("suiran", "хотя́"),
    "如果": ("ruguo", "е́сли"),
    "为了": ("weile", "для того́ что́бы"),
    "关于": ("guanyu", "о"),
    "例如": ("liru", "наприме́р"),
    "特别": ("tebie", "осо́бенно"),
    "经常": ("jingchang", "ча́сто"),
    "最近": ("zuijin", "в после́днее вре́мя"),
    "以前": ("yiqian", "ра́ньше"),
    "以后": ("yihou", "по́сле"),
    "护照": ("huzhao", "па́спорт"),
    "签证": ("qianzheng", "ви́за"),
    "申请": ("shenqing", "заявле́ние"),
    "表格": ("biaoge", "бланк"),
    "签名": ("qianming", "по́дпись"),
    "照片": ("zhaopian", "фотогра́фия"),
    "国籍": ("guoji", "гражда́нство"),
    "地址": ("dizhi", "а́дрес"),
    "职业": ("zhiye", "профе́ссия"),
    "目的": ("mudi", "цель"),
    "入境": ("rujing", "въезд"),
    "出境": ("chujing", "вые́зд"),
    "海关": ("haiguan", "тамо́жня"),
    "酒店": ("jiudian", "гости́ница"),
    "预约": ("yuyue", "за́пись"),
    "取消": ("quxiao", "отмени́ть"),
    "确认": ("queren", "подтверди́ть"),
    "支付": ("zhifu", "опла́та"),
    "现金": ("xianjin", "нали́чные"),
    "收据": ("shouju", "квита́нция"),
    "大使馆": ("dashiguan", "посо́льство"),
    "听力": ("tingli", "ауди́рование"),
    "写作": ("xiezuo", "письмо́"),
    "口语": ("kouyu", "устна́я речь"),
    "语法": ("yufa", "грамма́тика"),
    "词汇": ("cihui", "ле́ксика"),
    "题目": ("timu", "зада́ние"),
    "答案": ("daan", "отве́т"),
    "分数": ("fenshu", "балл"),
    "证书": ("zhengshu", "свиде́тельство"),
    "报名": ("baoming", "регистра́ция"),
    "考场": ("kaochang", "аудито́рия"),
    "身份证": ("shenfenzheng", "удостовере́ние ли́чности"),
    "姓名": ("xingming", "и́мя и фами́лия"),
    "性别": ("xingbie", "пол"),
    "年龄": ("nianling", "во́зраст"),
    "地铁": ("ditie", "метро́"),
    "公交": ("gongjiao", "авто́бус"),
    "站台": ("zhantai", "платфо́рма"),
    "出口": ("chukou", "вы́ход"),
    "入口": ("rukou", "вход"),
    "红绿灯": ("honglvdeng", "светофо́р"),
    "堵车": ("duche", "про́бка"),
    "步行": ("buxing", "пешко́м"),
    "自行车": ("zixingche", "велосипе́д"),
    "价格": ("jiage", "цена́"),
    "水果": ("shuiguo", "фру́кты"),
    "蔬菜": ("shucai", "о́вощи"),
    "面包": ("mianbao", "хлеб"),
    "牛奶": ("niunai", "молоко́"),
    "鸡蛋": ("jidan", "яйцо́"),
    "咖啡": ("kafei", "ко́фе"),
    "苹果": ("pingguo", "я́блоко"),
    "香蕉": ("xiangjiao", "бана́н"),
    "大米": ("dami", "рис"),
    "尺寸": ("chicun", "разме́р"),
    "购物袋": ("gouwudai", "паке́т"),
    "打折": ("dazhe", "ски́дка"),
    "付款": ("fukuan", "платёж"),
    "找零": ("zhaoling", "сда́ча"),
    "公寓": ("gongyu", "кварти́ра"),
    "房东": ("fangdong", "арендода́тель"),
    "房租": ("fangzu", "аре́ндная пла́та"),
    "押金": ("yajin", "зало́г"),
    "钥匙": ("yaoshi", "ключ"),
    "家具": ("jiaju", "ме́бель"),
    "厨房": ("chufang", "ку́хня"),
    "卫生间": ("weishengjian", "туале́т"),
    "窗户": ("chuanghu", "окно́"),
    "电梯": ("dianti", "лифт"),
    "楼层": ("louceng", "эта́ж"),
    "邻居": ("linju", "сосе́д"),
    "暖气": ("nuanqi", "отопле́ние"),
    "空调": ("kongtiao", "кондиционе́р"),
    "修理": ("xiuli", "ремо́нт"),
    "阳台": ("yangtai", "балко́н"),
    "宿舍": ("sushe", "общежи́тие"),
    "图书馆": ("tushuguan", "библиоте́ка"),
    "食堂": ("shitang", "столо́вая"),
    "注册": ("zhuce", "регистра́ция"),
    "学生证": ("xueshengzheng", "студе́нческий биле́т"),
    "奖学金": ("jiangxuejin", "стипе́ндия"),
    "保险": ("baoxian", "страхо́вка"),
    "同学": ("tongxue", "однокур́сник"),
    "教室": ("jiaoshi", "аудито́рия"),
    "作业": ("zuoye", "дома́шнее зада́ние"),
    "毕业": ("biye", "оконча́ние"),
    "留学": ("liuxue", "уче́ба за грани́цей"),
    "中午": ("zhongwu", "полдень"),
    "下午": ("xiawu", "после полу́дня"),
    "星期一": ("xingqiyi", "понеде́льник"),
    "星期二": ("xingqier", "вто́рник"),
    "星期三": ("xingqisan", "среда́"),
    "星期四": ("xingqisi", "четве́рг"),
    "星期五": ("xingqiwu", "пя́тница"),
    "星期六": ("xingqiliu", "суббо́та"),
    "星期日": ("xingqiri", "воскресе́нье"),
    "点钟": ("dianzhong", "час"),
    "分钟": ("fenzhong", "мину́та"),
    "小时": ("xiaoshi", "час"),
    "零": ("ling", "ноль"),
    "百": ("bai", "сто"),
    "千": ("qian", "ты́сяча"),
    "万": ("wan", "де́сять ты́сяч"),
    "半": ("ban", "полови́на"),
    "米饭": ("mifan", "рис"),
    "老师": ("laoshi", "учи́тель"),
    "学生": ("xuesheng", "студе́нт"),
    "爸爸": ("baba", "па́па"),
    "妈妈": ("mama", "ма́ма"),
    "朋友": ("pengyou", "друг"),
    "天气": ("tianqi", "пого́да"),
    "医院": ("yiyuan", "больни́ца"),
    "医生": ("yisheng", "врач"),
    "车站": ("chezhan", "ста́нция"),
    "火车": ("huoche", "по́езд"),
    "飞机": ("feiji", "самолёт"),
    "地图": ("ditu", "ка́рта"),
    "超市": ("chaoshi", "суперма́ркет"),
    "商店": ("shangdian", "магази́н"),
    "衣服": ("yifu", "оде́жда"),
    "星期": ("xingqi", "неде́ля"),
    "电话": ("dianhua", "телефо́н"),
    "帮助": ("bangzhu", "по́мощь"),
    "问题": ("wenti", "вопро́с"),
    "明白": ("mingbai", "поня́ть"),
    "大学": ("daxue", "университе́т"),
    "专业": ("zhuanye", "специа́льность"),
    "课程": ("kecheng", "курс"),
    "考试": ("kaoshi", "экза́мен"),
    "成绩": ("chengji", "оце́нка"),
    "合同": ("hetong", "догово́р"),
    "工资": ("gongzi", "зарпла́та"),
    "同事": ("tongshi", "колле́га"),
    "经理": ("jingli", "управля́ющий"),
    "会议": ("huiyi", "собра́ние"),
    "邮件": ("youjian", "письма́"),
    "机场": ("jichang", "аэропо́рт"),
    "行李": ("xingli", "бага́ж"),
    "司机": ("siji", "води́тель"),
    "方向": ("fangxiang", "направле́ние"),
    "汽车": ("qiche", "автомоби́ль"),
    "船": ("chuan", "су́дно"),
    "票": ("piao", "биле́т"),
    "肉": ("rou", "мя́со"),
    "鱼": ("yu", "ры́ба"),
    "盐": ("yan", "соль"),
    "糖": ("tang", "са́хар"),
    "茶": ("cha", "чай"),
    "水": ("shui", "вода́"),
    "房子": ("fangzi", "дом"),
    "房间": ("fangjian", "ко́мната"),
    "床": ("chuang", "крова́ть"),
    "桌子": ("zhuozi", "стол"),
    "椅子": ("yizi", "стул"),
    "银行": ("yinhua", "банк"),
    "时间": ("shijian", "вре́мя"),
    "年": ("nian", "год"),
    "月": ("yue", "ме́сяц"),
    "日": ("ri", "день"),
    "秒": ("miao", "секу́нда"),
    "点": ("dian", "час"),
    "分": ("fen", "мину́та"),
}

# 银行的拼音写错了，下面修正。原创表里的笔误不能进词书。
ORIGINAL["银行"] = ("yinhang", "банк")
ORIGINAL["同学"] = ("tongxue", "одноку́рсник")
ORIGINAL["请"] = ("qing", "пожа́луйста")
ORIGINAL["工作"] = ("gongzuo", "рабо́та")
ORIGINAL["贵"] = ("gui", "дорого́й")
ORIGINAL["必须"] = ("bixu", "до́лжен")
ORIGINAL["一般"] = ("yiban", "обы́чно")
ORIGINAL["简历"] = ("jianli", "резюме́")
ORIGINAL["同意"] = ("tongyi", "согла́сие")
ORIGINAL["解决"] = ("jiejue", "реши́ть")
ORIGINAL["出生"] = ("chusheng", "рожде́ние")
ORIGINAL["理解"] = ("lijie", "понима́ние")
ORIGINAL["性别"] = ("xingbie", "пол")

CYR = re.compile(r"[\u0400-\u04FF]")
HAN = re.compile(r"[\u4e00-\u9fff]")
TONE = str.maketrans({
    "ā": "a", "á": "a", "ǎ": "a", "à": "a",
    "ē": "e", "é": "e", "ě": "e", "è": "e",
    "ī": "i", "í": "i", "ǐ": "i", "ì": "i",
    "ō": "o", "ó": "o", "ǒ": "o", "ò": "o",
    "ū": "u", "ú": "u", "ǔ": "u", "ù": "u",
    "ǖ": "v", "ǘ": "v", "ǚ": "v", "ǜ": "v", "ü": "v",
    "ń": "n", "ň": "n", "ǹ": "n",
})

# 词典里的第一义项不是学习者要的那一个时，用上面的原创释义。
PREFER = {
    "谢谢", "请", "对不起", "再见", "妈妈", "名字", "多少", "现在", "工作",
    "便宜", "贵", "读", "零", "点", "分", "月", "出生", "酒店", "入境", "出境",
    "听力", "分数", "题目", "理解", "申请", "取消", "确认", "预约", "年龄",
    "词汇", "俄罗斯", "觉得", "考场", "星期日", "天气", "左边", "需要", "必须",
    "一般", "以前", "专业", "成绩", "简历", "经理", "职业", "性别", "现金",
    "出口", "步行", "苹果", "尺寸", "购物袋", "打折", "找零", "房租", "押金",
    "家具", "楼层", "暖气", "修理", "宿舍", "食堂", "注册", "学生证", "作业",
    "留学", "同意", "解决",
}
PIN = {
    "读": "du",
    "便宜": "pianyi",
    "了": "le",
    "还": "hai",
    "长": "chang",
    "行": "xing",
    "发": "fa",
    "教": "jiao",
    "数": "shu",
    "都": "dou",
    "只": "zhi",
    "觉": "jue",
    "乐": "le",
    "重": "zhong",
    "干": "gan",
    "假": "jia",
    "种": "zhong",
    "倒": "dao",
    "传": "chuan",
    "量": "liang",
    "血": "xue",
    "为": "wei",
    "系": "xi",
    "调": "tiao",
    "兴": "xing",
    "约": "yue",
    "载": "zai",
    "着": "zhe",
    "中": "zhong",
    "转": "zhuan",
    "作": "zuo",
}


def has_cyr(text: str) -> bool:
    return CYR.search(text) is not None


def strip_tones(text: str) -> str:
    text = (
        text.replace("\u0301", "")
        .replace("\u0300", "")
        .replace("\u0304", "")
        .replace("\u030c", "")
    )
    text = text.translate(TONE).lower()
    return "".join(ch for ch in text if "a" <= ch <= "z")


def split_senses(text: str) -> list[str]:
    parts: list[str] = []
    buf: list[str] = []
    depth = 0
    for ch in text:
        if ch == "(":
            depth += 1
            buf.append(ch)
        elif ch == ")":
            depth = max(0, depth - 1)
            buf.append(ch)
        elif depth == 0 and ch in "|;；":
            parts.append("".join(buf).strip())
            buf = []
        elif depth == 0 and ch in ",，":
            parts.append("".join(buf).strip())
            buf = []
        else:
            buf.append(ch)
    tail = "".join(buf).strip()
    if tail:
        parts.append(tail)
    return [p for p in parts if p]


def learner_gloss(text: str) -> str:
    senses = []
    for part in split_senses(text):
        if not has_cyr(part):
            continue
        latin = sum(ch.isascii() and ch.isalpha() for ch in part)
        cyr = sum(1 for ch in part if CYR.match(ch))
        if latin > cyr:
            continue
        senses.append(part)
        break
    return " | ".join(senses)


def gloss_ok(gloss: str) -> bool:
    if not gloss or not has_cyr(gloss):
        return False
    if gloss.count("(") != gloss.count(")"):
        return False
    if re.search(r"[A-Za-z]{3,}", gloss):
        return False
    return True


def load_dict() -> dict[str, list[tuple[int, int, str, str]]]:
    """word -> [(rank, -freq, pinyin, ru)]"""
    by: dict[str, list[tuple[int, int, str, str]]] = {}
    with DICT.open(encoding="utf-8") as handle:
        next(handle)
        for line in handle:
            cols = line.rstrip("\n").split("\t")
            if len(cols) < 7:
                continue
            word, _trad, py, _disp, _pos, freq, ru = cols[:7]
            src = cols[8] if len(cols) > 8 else ""
            if not word or not py or not HAN.search(word):
                continue
            if not re.fullmatch(r"[a-z]+", py):
                continue
            gloss = learner_gloss(ru)
            if not gloss:
                continue
            rank = SRC_RANK.get(src, 9 if src in BAD_SRC or src not in SRC_RANK else 6)
            if src in BAD_SRC:
                rank = 9
            try:
                freq_n = int(freq)
            except ValueError:
                freq_n = 0
            by.setdefault(word, []).append((rank, -freq_n, py, gloss))
    return by


def load_overrides() -> dict[str, list[tuple[str, str]]]:
    by: dict[str, list[tuple[str, str]]] = {}
    if not OVERRIDES.exists():
        return by
    for line in OVERRIDES.read_text(encoding="utf-8").splitlines():
        if not line or line.startswith("#"):
            continue
        cols = line.split("\t")
        if len(cols) < 3:
            continue
        word, reading, ru = cols[0], cols[1], cols[2]
        gloss = learner_gloss(ru)
        if word and gloss:
            by.setdefault(word, []).append((strip_tones(reading), gloss))
    return by


def load_theme(path: Path) -> list[tuple[str, str, str]]:
    rows = []
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line or line.startswith("#"):
            continue
        cols = line.split("\t")
        if len(cols) < 3:
            continue
        word, py, ru = cols[0].strip(), cols[1].strip(), cols[2].strip()
        gloss = learner_gloss(ru) or (ru if has_cyr(ru) else "")
        if word and re.fullmatch(r"[a-z]+", py) and gloss:
            rows.append((word, py, gloss))
    return rows


def lookup(word: str, dictionary, overrides) -> tuple[str, str, str] | None:
    pin = PIN.get(word)
    if word in PREFER and word in ORIGINAL:
        py, gloss = ORIGINAL[word]
        return py, gloss, "orig"
    if word in overrides:
        for reading, gloss in overrides[word]:
            if pin and reading and reading != pin:
                continue
            if not gloss_ok(gloss):
                continue
            py = pin or reading
            if py:
                return py, gloss, "override"
    cands = list(dictionary.get(word, []))
    if pin:
        cands = [item for item in cands if item[2] == pin]
    cands.sort()
    for _rank, _freq, py, gloss in cands:
        if gloss_ok(gloss):
            return py, gloss, "dict"
    if word in ORIGINAL:
        py, gloss = ORIGINAL[word]
        if not pin or py == pin:
            return py, gloss, "orig"
    return None


def write_book(name: str, meta: dict, rows: list[tuple[str, str, str, str]]) -> None:
    lines = [
        f"# name: {meta['title']}",
        f"# category: {meta['category']}",
        f"# description: {meta['description']}",
        "# license: CC-BY-SA-4.0",
        "# 词条按主题从本仓库可再分发的词典整理，不是任何教材的词表。",
        "# 俄语取自 data/gloss-overrides.tsv 或 ime/src/dict.tsv 的义项，见 NOTICE.md。",
        "# 来源标成 orig 的行是旁译项目原创；标成 theme 的行来自 dictionaries/ 里的项目词表。",
        "# 列：简体<TAB>拼音<TAB>俄语",
    ]
    seen = set()
    kept = []
    for word, py, ru, src in rows:
        if word in seen:
            continue
        seen.add(word)
        kept.append((word, py, ru, src))
        lines.append(f"{word}\t{py}\t{ru}")
    text = "\n".join(lines) + "\n"
    (OUT / name).write_text(text, encoding="utf-8")
    orig = [word for word, _py, _ru, src in kept if src == "orig"]
    theme = [word for word, _py, _ru, src in kept if src == "theme"]
    print(f"{name}\t{len(kept)}\torig={len(orig)}\ttheme={len(theme)}")
    if orig:
        print("  orig:", "、".join(orig))


def main() -> None:
    dictionary = load_dict()
    overrides = load_overrides()
    travel = load_theme(ROOT / "dictionaries" / "travel.tsv")
    work = {word: (py, ru) for word, py, ru in load_theme(ROOT / "dictionaries" / "work.tsv")}

    def rows_for(words: list[str], extra: list[tuple[str, str, str]] | None = None) -> list[tuple[str, str, str, str]]:
        out = []
        missing = []
        seen = set()
        for word, py, ru in extra or []:
            out.append((word, py, ru, "theme"))
            seen.add(word)
        for word in words:
            if word in seen:
                continue
            if word in work and word in {"截止日期", "会议纪要", "报销单"}:
                py, ru = work[word]
                out.append((word, py, ru, "theme"))
                seen.add(word)
                continue
            found = lookup(word, dictionary, overrides)
            if not found:
                missing.append(word)
                continue
            py, ru, src = found
            out.append((word, py, ru, src))
            seen.add(word)
        if missing:
            raise SystemExit("缺少词条: " + "、".join(missing))
        return out

    books = [
        ("a1.tsv", {
            "id": "a1", "title": "基础俄语 A1", "category": "基础等级",
            "description": "问候、人称和每天都会用到的词。",
            "cover_label": "A1", "motif": 0,
        }, ["你好", "谢谢", "再见", "请", "对不起", "是", "不", "我", "你", "他", "她", "我们", "朋友", "老师", "学生", "人", "家", "爸爸", "妈妈", "水", "茶", "米饭", "吃", "喝", "去", "来", "有", "没有", "今天", "明天", "昨天", "现在", "早上", "晚上", "大", "小", "好", "名字", "中国", "俄罗斯", "汉语", "俄语", "学习", "工作", "喜欢", "知道", "什么", "哪里", "多少", "一", "二", "三", "四", "五", "六", "七", "八", "九", "十", "也", "和", "在", "这", "那", "谁"]),
        ("a2.tsv", {
            "id": "a2", "title": "基础俄语 A2", "category": "基础等级",
            "description": "天气、出行、购物和把句子连起来的词。",
            "cover_label": "A2", "motif": 1,
        }, ["天气", "雨", "冷", "热", "医院", "医生", "药", "病", "车站", "火车", "飞机", "出租车", "地图", "左边", "右边", "超市", "商店", "钱", "便宜", "贵", "衣服", "鞋", "红色", "蓝色", "白色", "黑色", "星期", "小时", "分钟", "起床", "睡觉", "洗澡", "电话", "手机", "帮助", "问题", "明白", "慢", "快", "一起", "因为", "所以", "但是", "可以", "需要", "想", "觉得", "看", "听", "说", "读", "写", "买", "卖", "开", "关", "新", "旧", "多", "少"]),
        ("b1.tsv", {
            "id": "b1", "title": "基础俄语 B1", "category": "基础等级",
            "description": "看法、计划和学习工作里更抽象的词。",
            "cover_label": "B1", "motif": 2,
        }, ["意见", "同意", "反对", "决定", "计划", "经验", "机会", "解决", "比较", "重要", "可能", "应该", "必须", "虽然", "如果", "为了", "关于", "例如", "特别", "一般", "经常", "最近", "以前", "以后", "文化", "历史", "社会", "经济", "环境", "发展", "教育", "大学", "专业", "课程", "考试", "成绩", "面试", "简历", "合同", "工资", "同事", "经理", "会议", "邮件", "通知", "讨论", "建议", "责任", "目标", "结果", "原因", "影响", "选择", "改变", "继续", "开始", "完成"]),
        ("exam.tsv", {
            "id": "exam", "title": "对外俄语等级考试", "category": "等级考试",
            "description": "按考试里常见的办事和语言话题整理，不是官方大纲。",
            "cover_label": "考试", "motif": 3,
        }, ["护照", "签证", "申请", "表格", "签名", "照片", "出生", "国籍", "地址", "职业", "目的", "入境", "出境", "海关", "行李", "机场", "酒店", "预约", "取消", "确认", "支付", "现金", "收据", "警察", "大使馆", "翻译", "理解", "阅读", "听力", "写作", "口语", "语法", "词汇", "题目", "答案", "分数", "证书", "报名", "考场", "身份证", "姓名", "性别", "年龄"]),
        ("traffic.tsv", {
            "id": "traffic", "title": "生活场景：交通", "category": "生活场景",
            "description": "机场、车站和路上会用到的词。",
            "cover_label": "交通", "motif": 4,
        }, ["地铁", "公交", "出租车", "火车", "飞机", "票", "车站", "司机", "路", "桥", "机场", "出口", "入口", "站台", "行李", "地图", "方向", "步行", "汽车", "船", "自行车", "红绿灯", "堵车"]),
        ("shopping.tsv", {
            "id": "shopping", "title": "生活场景：购物", "category": "生活场景",
            "description": "超市、价格和每天要买的东西。",
            "cover_label": "购物", "motif": 5,
        }, ["超市", "商店", "价格", "便宜", "贵", "现金", "收据", "衣服", "鞋", "水果", "蔬菜", "面包", "牛奶", "肉", "鱼", "鸡蛋", "盐", "糖", "水", "茶", "咖啡", "苹果", "香蕉", "大米", "尺寸", "颜色", "购物袋", "打折", "付款", "找零"]),
        ("rent.tsv", {
            "id": "rent", "title": "生活场景：租房", "category": "生活场景",
            "description": "看房、签约和屋子里的东西。",
            "cover_label": "租房", "motif": 6,
        }, ["房子", "房间", "公寓", "房东", "房租", "押金", "合同", "钥匙", "家具", "床", "桌子", "椅子", "厨房", "卫生间", "窗户", "电梯", "楼层", "地址", "邻居", "暖气", "空调", "修理", "阳台"]),
        ("study.tsv", {
            "id": "study", "title": "留学办事", "category": "留学办事",
            "description": "学校、宿舍和到了以后要办的手续。",
            "cover_label": "留学", "motif": 7,
        }, ["大学", "学生", "老师", "课程", "专业", "宿舍", "图书馆", "食堂", "注册", "学生证", "成绩", "奖学金", "签证", "护照", "大使馆", "银行", "保险", "医院", "申请", "截止日期", "同学", "教室", "作业", "考试", "毕业", "留学"]),
        ("numbers.tsv", {
            "id": "numbers", "title": "数字与时间", "category": "数字时间",
            "description": "数字、星期和一天里的时间。",
            "cover_label": "时间", "motif": 8,
        }, ["零", "一", "二", "三", "四", "五", "六", "七", "八", "九", "十", "百", "千", "万", "半", "点", "分", "秒", "小时", "分钟", "今天", "明天", "昨天", "早上", "中午", "下午", "晚上", "年", "月", "日", "星期", "现在", "时间", "星期一", "星期二", "星期三", "星期四", "星期五", "星期六", "星期日", "点钟"]),
    ]

    OUT.mkdir(exist_ok=True)
    manifest_books = []
    for filename, meta, words in books:
        extra = travel if meta["id"] == "traffic" else None
        built = rows_for(words, extra)
        write_book(filename, meta, built)
        manifest_books.append({
            "id": meta["id"],
            "title": meta["title"],
            "category": meta["category"],
            "description": meta["description"],
            "cover_label": meta["cover_label"],
            "motif": meta["motif"],
            "count": len(built),
            "file": filename,
        })
    manifest = {
        "version": 1,
        "categories": ["全部", "基础等级", "生活场景", "留学办事", "等级考试", "数字时间"],
        "books": manifest_books,
    }
    (OUT / "manifest.json").write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2) + "\n",
        encoding="utf-8",
    )
    print("books", len(manifest_books))


if __name__ == "__main__":
    main()
