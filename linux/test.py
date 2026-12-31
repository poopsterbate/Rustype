"""Use an isolated, real IBus daemon with a test client and a temporary HOME."""
import os, subprocess, time, sqlite3
from pathlib import Path
import gi
gi.require_version('IBus','1.0')
from gi.repository import IBus, GLib

def pump(seconds=.15):
    end=time.monotonic()+seconds
    while time.monotonic()<end:
        while GLib.MainContext.default().iteration(False):
            pass
        time.sleep(.005)

IBus.init()
subprocess.run(['ibus-daemon','--daemonize','--replace','--cache=none','--panel=disable','--config=disable','--emoji-extension=disable'],check=True)
pump(.8)
bus=IBus.Bus.new()
assert bus.is_connected()
assert 'rustype' in [e.get_name() for e in bus.list_engines()]
ctx=bus.create_input_context('rustype-test')
assert ctx
texts=[]
pages=[]
aux=[]
ctx.connect('commit-text',lambda _,v:texts.append(v.get_text()))
ctx.connect('update-lookup-table',lambda _,v,visible:pages.append([v.get_candidate(i).get_text() for i in range(v.get_number_of_candidates())]) if visible else None)
ctx.connect('update-auxiliary-text',lambda _,v,visible:aux.append(v.get_text()) if visible else None)
ctx.set_capabilities(31)
ctx.focus_in()
pump()
ctx.set_engine('rustype')
pump(.8)
assert ctx.get_engine() and ctx.get_engine().get_name()=='rustype'
def key(k,mods=0):
    return ctx.process_key_event(k,0,mods)
def send(s):
    for ch in s:
        assert key(ord(ch)), ch
    pump()
def process():
    for d in Path('/proc').glob('[0-9]*'):
        try:
            if d.stat().st_uid==os.getuid() and (d/'comm').read_text().strip()=='rustype-ibus':
                return d
        except (FileNotFoundError, PermissionError):
            continue
    raise AssertionError("Rustype did not start")
def mapped(proc):
    return [s for s in (proc/'maps').read_text().splitlines() if '/usr/lib/rustype/engine-' in s]
def check_uses(count):
    with sqlite3.connect('.local/share/rustype/choices.sqlite3') as db:
        rows=db.execute("SELECT code,written,uses FROM choices ORDER BY code").fetchall()
        assert ('nihao','你好',count) in rows,(count,rows)
    db.close()
    print('Verified',count,'learned greeting(s)')
send('nih')
assert pages and pages[-1][0]=='你好',pages[-1:]
proc=process()
assert 'engine-0.0.1.so' in str(mapped(proc))
Path('composing').touch()
pump(2.4)
assert 'engine-0.0.1.so' in str(mapped(proc))
send('ao ')
assert texts==['你好'],texts
check_uses(1)
pump(2)
assert mapped(proc) and 'engine-0.0.1.so' not in str(mapped(proc)),mapped(proc)
print('In-place engine reload passed with unfinished Pinyin in PID',proc.name)
send('nihao')
pump(.8)
assert any('hello' in line and 'nǐ' in line for line in aux),aux[-3:]
send('1')
check_uses(2)
send('hello nihao ')
check_uses(3)
assert ''.join(texts)=='你好你好hello 你好',texts
key(0xffe1)
key(0xffe1,1<<30)
send('numbar')
assert pages[-1][0]=='number',pages[-1]
assert key(0xff09)
pump()
assert texts[-1]=='number',texts
key(0xffe1)
key(0xffe1,1<<30)
pump()
ctx.property_activate('4',1)
pump()
send('zhongguo ')
assert texts[-1]=='中國',texts
n=len(texts)
for purpose,hints in [(8,0),(9,0),(0,1<<11)]:
    ctx.set_content_type(purpose,hints)
    pump()
    assert not any(key(ord(c)) for c in 'nihao 123')
    assert len(texts)==n
ctx.set_content_type(0,0)
pump()
send('nihao ')
assert texts[-1]=='你好',texts
check_uses(4)
print('IBus candidate UI, translation, typing, script, private fields passed')
for suffix,kind in [('rtwords','words'),('rtprefs','settings')]:
    f=Path('test.'+suffix)
    subprocess.run(['rustype-ibus','--export-'+kind,str(f)],check=True)
    assert f.stat().st_mode & 0o077==0
    subprocess.run(['rustype-ibus','--import-'+kind,str(f)],check=True)
assert '你好' in Path('test.rtwords').read_text()
check_uses(4)
print('Local learning and backup round trips passed')
ctx.focus_out()
ctx.destroy()
pump()
bus.exit(False)
