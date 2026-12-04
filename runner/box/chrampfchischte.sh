#!/bin/bash
# Chrampfchischte (job queue runner for a many-core box). Built 4 Dec 2026 for a rented 384-thread search box.
# Job file $Q/todo/<name>.job: line 1 = "RAM_GB THREADS", rest = shell script (run with bash, cwd $Q/out/<name>/).
# Starts a job when free RAM > RAM_GB + 10 GB and running declared threads + THREADS <= MAXT. Output -> $Q/out/<name>/{stdout.log,rc}.
# Done job files move to $Q/done/. The box can vanish: jobs write their own checkpoints into their cwd.
# Order: oldest mtime first (clients back-date urgent jobs, see ../qsub.sh). Jobs declaring >= 5 GB are treated as Lean jobs:
# their full RAM is reserved (all of them together <= BIGCAP GB) and they skip the thread cap.
# Start: nohup bash chrampfchischte.sh &   (Linux: reads /proc/meminfo)
# pnp-row-toolkit: GENERALISED copy (queue directory from $CQ_DIR, default ~/q). Logic unchanged.
Q=${CQ_DIR:-$HOME/q}; MAXT=${MAXT:-360}; mkdir -p $Q/todo $Q/run $Q/done $Q/out
exec >>$Q/runner.log 2>&1
echo "$(date -u +%FT%TZ) runner start pid $$"
while :; do
  for r in $Q/run/*.job; do [ -e "$r" ] || continue; n=$(basename $r .job)
    if [ -e $Q/out/$n/rc ]; then mv $r $Q/done/; echo "$(date -u +%FT%TZ) done $n rc=$(cat $Q/out/$n/rc)"; fi
  done
  used=0; for r in $Q/run/*.job; do [ -e "$r" ] || continue; set -- $(head -1 $r); used=$((used+${2:-1})); done
  for j in $(ls -tr $Q/todo/*.job 2>/dev/null); do n=$(basename $j .job)
    set -- $(head -1 $j); ram=${1:-2}; thr=${2:-1}
    free=$(awk '/MemAvailable/{print int($2/1048576)}' /proc/meminfo)
    # RAM already promised to jobs that started in the last 60 s is not yet visible: subtract it
    [ $((free - ${pend:-0})) -gt $((ram+10)) ] || continue
    # jobs that declare >= 5 GB (Lean) grow after start: reserve declared RAM, cap BIGCAP (140 GB on a 125 GB box worked: most >= 5 GB search jobs over-declare) plus 20 GB real headroom
    if [ $ram -ge 5 ]; then big=0; for r in $Q/run/*.job; do [ -e "$r" ] || continue; x=$(head -1 $r | cut -d' ' -f1); [ "${x:-0}" -ge 5 ] && big=$((big+x)); done; [ $((big+ram)) -le ${BIGCAP:-140} ] || continue; [ $((free - ${pend:-0})) -gt $((ram+20)) ] || continue; fi
    # the thread cap applies to searches; Lean memory checks (>= 5 GB declared) are limited by the RAM reservation above and may exceed it
    if [ $ram -lt 5 ]; then [ $((used+thr)) -le $MAXT ] || continue; fi
    mkdir -p $Q/out/$n; mv $j $Q/run/; tail -n +2 $Q/run/$n.job > $Q/out/$n/job.sh
    ( cd $Q/out/$n && setsid nohup bash -c 'bash job.sh > stdout.log 2>&1; echo $? > rc.tmp; mv rc.tmp rc' >/dev/null 2>&1 & )
    used=$((used+thr)); pend=$(( ${pend:-0} + ram )); echo "$(date -u +%FT%TZ) start $n ram=$ram thr=$thr free=$free used=$used"
  done
  sleep 20; pend=0
done
