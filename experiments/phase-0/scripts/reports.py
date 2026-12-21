#!/usr/bin/env python3
"""Times each report. usage: reports.py clickhouse|postgres|postgres-tuned [runs] [only names containing this text]"""
import os, re, subprocess, sys, time, urllib.request
os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))
SQL = {'clickhouse': 'sql/clickhouse/reports.sql', 'postgres': 'sql/postgres/reports.sql', 'postgres-tuned': 'sql/postgres/reports-tuned.sql'}
kind, runs, only = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 3, sys.argv[3] if len(sys.argv) > 3 else ''
def ch(q):
    r = urllib.request.urlopen(urllib.request.Request('http://127.0.0.1:18123/?database=dwell', q.encode()), timeout=120)
    return r.read().decode()
def pg(q):
    r = subprocess.run(['docker', 'compose', 'exec', '-T', 'postgres', 'psql', '-U', 'postgres', '-d', 'dwell', '-qAt', '-F\t'],
                       input=f"SET statement_timeout='100s';\n\\timing on\n{q};", capture_output=True, text=True)
    return r.stdout if not r.stderr.strip() else r.stdout + 'ERROR ' + r.stderr.strip()
for name, sql in re.findall(r'-- name: ([^\n]+)\n(.+?)(?=\n-- name|\Z)', open(SQL[kind]).read(), re.S):
    if only not in name: continue
    times = []
    for _ in range(runs):
        start = time.time()
        if kind == 'clickhouse': out = ch(sql); times.append(time.time() - start)
        else:
            out = pg(sql); m = re.search(r'Time: ([\d.]+) ms', out)
            if not m: break
            times.append(float(m[1]) / 1000); out = re.sub(r'Time: .*\n?', '', out)
    shown = ' | '.join(out.strip().split('\n'))[:110].replace('\t', ' ')
    print(f"{name:45} first {times[0]:7.3f}s  best {min(times):7.3f}s   {shown}" if times else f"{name:45} FAILED {shown}", flush=True)
