# box.inc : shared settings for the client scripts of Chrampfchischte (job queue runner for a many-core box). Sourced, not run.
# BOX      ssh host (alias) of the box; required. The box belongs to a stranger: nothing secret ever goes there.
# CQ_DIR   queue directory ON THE BOX, relative to its home or absolute (default q; must match the runner's $CQ_DIR)
# QLOCAL   local mirror: jobs/ (submitted job files) and out/ (pulled results); default ~/.chrampfchischte
# One persistent multiplexed ssh connection, with retries (sshd on rented boxes refuses now and then).
# pnp-row-toolkit: generalised from the fleet's client include (the box address was hard-coded there).
BOX=${BOX:?set BOX to the ssh host alias of the many-core box}
CQ_DIR=${CQ_DIR:-q}
QLOCAL=${QLOCAL:-$HOME/.chrampfchischte}
VSSH="ssh -o BatchMode=yes -o ConnectTimeout=15 -o ControlMaster=auto -o ControlPath=$HOME/.ssh/cm-cq-%r@%h:%p -o ControlPersist=30m -o ServerAliveInterval=20"
vtry(){ local i; for i in 1 2 3 4 5 6 7 8; do "$@" 2>/dev/null && return 0; sleep 5; done; return 1; }
