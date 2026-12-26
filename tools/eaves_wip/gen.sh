cd /tmp/claude-0/s/929180206508/scratchpad/levels; for i in 1 2 3 4; do python3 z$i.py >o$i || exit 1; done; cd /home/user/wt-levels; target/debug/validate-levels 2>&1 | grep -v '^ok'
