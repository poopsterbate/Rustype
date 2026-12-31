"""Run the macOS backup interface from the universal engine against a scratch profile."""
import ctypes as ct
from pathlib import Path
import os, sys

root=Path(sys.argv[2]).resolve()
assert Path(os.environ["HOME"]).resolve()==root/"test-home"
transfer=ct.CDLL(sys.argv[1]).rt_transfer
transfer.argtypes=[ct.c_char_p,ct.c_uint32,ct.POINTER(ct.c_int32),ct.c_size_t]
transfer.restype=ct.c_int
packs=Path("plugins/languages.tsv").read_text().splitlines()
fields=[2,0x123456,110,1,0,1,1,0,1,3,0,700,1,4]+[1]*len(packs)
values=(ct.c_int32*len(fields))(*fields)
words=root/"词库.rtwords"
prefs=root/"Türkçe.rtprefs"
sample="Rustype words 1\nnihao\t你好\t36\t3\t2\t1\n"
words.write_text(sample)
for op in (1,1,0):
    assert transfer(bytes(words),op,values,len(values))
assert words.read_text()==sample
assert transfer(bytes(prefs),2,values,len(values))
values[1]=0
assert transfer(bytes(prefs),3,values,len(values))
assert list(values)==fields
print("Native backup and preferences round trip passed.")
