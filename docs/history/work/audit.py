from pathlib import Path
from collections import Counter
import re,json
root=Path(__file__).resolve().parent
ref=(root/'reference'/'reference.go').read_text()
bundle=json.loads((root.parent/'outputs'/'Go-API-Cases.json').read_text())
c=bundle['cases']
assert len(c)==len(set(r['id'] for r in c))==25
assert Counter(r['expect'] for r in c)=={'accept':14,'reject':11}
out=(root/'reference'/'audit')
out.mkdir(exist_ok=True)
(out/'reference_test.go').write_text((root/'reference'/'reference_test.go').read_text().replace('package reference','package sample'))
cnt=0
for r in c:
    lines=r['source'].splitlines()
    if r['expect']=='reject':
        d=r['diagnostic']
        assert d['anchor'] in lines[d['primary_line']-1]
    if 'go_baseline' not in r: continue
    base=r['source']
    for ch in r['go_baseline']['changes']:
        assert base.count(ch['proposed'])==1
        base=base.replace(ch['proposed'],ch['go'])
    assert base[base.index('func '):].strip() in ref
    (out/(r['id'].lower()+'.go')).write_text(base)
    selectors=lambda text:re.findall(r'\.([a-zA-Z_]\w*)\(',text)
    assert selectors(base)==selectors(r['source'])
    cnt+=len(selectors(base))
    print(r['id'],len(selectors(base)),selectors(base),len(r['go_baseline']['changes']))
print('dot calls',cnt)
