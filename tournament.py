#!/usr/bin/env python3
"""Compare explicitly configured local model endpoints using repeatable tasks."""
import argparse, json, time, urllib.request, urllib.parse, pathlib, statistics
TASKS=[('arithmetic','Return only the integer: 17*23', '391'),('logic','Return only yes or no: all A are B, no B are C. Can an A be C?', 'no'),('python','Return only the integer printed by Python: print(sum(i*i for i in range(5)))','30'),('json','Return exactly this JSON object, without markdown: {"status":"ok"}', '{"status":"ok"}')]
def endpoint(url):
    p=urllib.parse.urlsplit(url)
    if p.scheme!='http' or p.hostname not in ('127.0.0.1','localhost','::1') or p.username or p.password: raise ValueError('Only local HTTP endpoints allowed')
    return url.rstrip('/')
def trial(candidate, task):
    name,prompt,expected=task; start=time.monotonic()
    body={'model':candidate['model'],'messages':[{'role':'user','content':prompt}],'temperature':0,'max_tokens':512}
    req=urllib.request.Request(endpoint(candidate['url'])+'/chat/completions',json.dumps(body).encode(),{'Content-Type':'application/json'})
    with urllib.request.urlopen(req,timeout=180) as r: obj=json.load(r)
    elapsed=time.monotonic()-start; answer=obj['choices'][0]['message']['content'].strip(); usage=obj.get('usage',{}); tokens=usage.get('completion_tokens')
    try: correct=json.loads(answer)==json.loads(expected) if name=='json' else answer.lower()==expected.lower()
    except ValueError: correct=False
    return {'task':name,'correct':correct,'seconds':elapsed,'completion_tokens':tokens,'end_to_end_tokens_s':tokens/elapsed if tokens is not None else None}
def rank(rows):
    return sorted(rows,key=lambda x:(-x['accuracy'],x['median_seconds']))
def main():
    p=argparse.ArgumentParser(); p.add_argument('registry'); p.add_argument('--report',default='model-ranking.json'); p.add_argument('--repeat',type=int,default=2); a=p.parse_args()
    if not 1<=a.repeat<=5: p.error('repeat must be 1..5')
    rows=[]; errors=[]
    for c in json.loads(pathlib.Path(a.registry).read_text()):
        if not c.get('enabled'): continue
        if not c.get('abliteration_verified'): errors.append({'model':c['model'],'error':'operator has not verified checkpoint provenance'}); continue
        try:
            results=[trial(c,t) for _ in range(a.repeat) for t in TASKS]; rows.append({'model':c['model'],'accuracy':sum(r['correct'] for r in results)/len(results),'median_seconds':statistics.median(r['seconds'] for r in results),'trials':results})
        except Exception as e: errors.append({'model':c['model'],'error':str(e)})
    pathlib.Path(a.report).write_text(json.dumps({'ranking':rank(rows),'errors':errors,'limitations':'Small smoke suite, not a coding or reasoning leaderboard; no automatic deployment.'},indent=2))
if __name__=='__main__': main()
