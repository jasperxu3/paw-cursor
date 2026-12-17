#!/usr/bin/env python3
"""把官网用到的 3 款字体截成 woff2，只保留页面里出现的字符。

依赖：fonttools、brotli（在 .run/landing/.venv 里装：
  python3 -m venv .run/landing/.venv && .run/landing/.venv/bin/pip install fonttools brotli）
源字体（不进 site/）放在 .run/landing/fonts-src/，文件名：
  ChillRoundGothic_Regular.ttf  ChillRoundGothic_Bold.ttf   寒蝉圆黑体（github.com/Warren2060/ChillRoundGothic，OFL 1.1）
  Fredoka.ttf                    Fredoka[wdth,wght].ttf      （github.com/google/fonts ofl/fredoka，OFL 1.1）
  RedHatText.ttf                 RedHatText[wght].ttf        （github.com/google/fonts ofl/redhattext，OFL 1.1）
对应 OFL 许可原文：fonts-src/*-OFL.txt，运行时复制到 site/assets/fonts/。
运行（仓库根目录）：
  .run/landing/.venv/bin/python site/scripts/subset_fonts.py
字符来源：site/index.html 里出现的全部字符 + ASCII 可见字符 + 常用中文标点和数字。
改了页面文案后重新跑一次即可。
"""
import re, shutil, sys
from pathlib import Path
from fontTools.ttLib import TTFont
from fontTools import subset
from fontTools.varLib import instancer

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / '.run/landing/fonts-src'
OUT = ROOT / 'site/assets/fonts'
HTML = ROOT / 'site/index.html'

def chars():
    s = set(HTML.read_text(encoding='utf-8'))
    s |= {chr(c) for c in range(0x20, 0x7F)}
    s |= set('，。、；：？！“”‘’（）《》〈〉【】—…·×→←↑↓0123456789 ')
    s -= {'\n', '\r', '\t'}
    return ''.join(sorted(s))

def run(src, dst, text, limits=None, keep_name=True):
    f = TTFont(SRC / src)
    opt = subset.Options()
    opt.flavor = 'woff2'
    opt.layout_features = ['kern', 'liga', 'calt', 'ccmp', 'locl', 'mark', 'mkmk']
    opt.name_IDs = ['*']
    opt.notdef_outline = True
    opt.drop_tables += ['DSIG']
    sub = subset.Subsetter(opt)
    sub.populate(text=text)
    sub.subset(f)
    if limits:  # 先截字再限制可变轴范围，体积更小
        f = instancer.instantiateVariableFont(f, limits)
    f.flavor = 'woff2'
    f.save(OUT / dst)
    print(f'{dst}: {(OUT/dst).stat().st_size/1024:.1f} KB')

def main():
    OUT.mkdir(parents=True, exist_ok=True)
    t = chars()
    run('ChillRoundGothic_Regular.ttf', 'ChillRoundGothic-Regular.woff2', t)
    run('ChillRoundGothic_Bold.ttf', 'ChillRoundGothic-Bold.woff2', t)
    run('Fredoka.ttf', 'Fredoka.woff2', t, {'wdth': 100, 'wght': (500, 600)})
    run('RedHatText.ttf', 'RedHatText.woff2', t, {'wght': (500, 700)})
    for n in ('ChillRound', 'Fredoka', 'RedHatText'):
        shutil.copy(SRC / f'{n}-OFL.txt', OUT / f'{n}-OFL.txt')
    print('chars:', len(t))

if __name__ == '__main__':
    sys.exit(main())
