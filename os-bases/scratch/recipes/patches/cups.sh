# CUPS ends when there's nothing to do (IdleExitTimeout), but as it comes only when nothing at all is planned: a day after the last
# page, whose name it still lists. What's planned for later is done when it starts again.
sed -i 's/if (timeout == 86400 && OnDemand && IdleExitTimeout &&/if (timeout > IdleExitTimeout \&\& OnDemand \&\& IdleExitTimeout \&\&/' scheduler/main.c
grep -q 'timeout > IdleExitTimeout && OnDemand' scheduler/main.c || { echo "error: cups' scheduler/main.c changed: look at recipes/patches/cups.sh"; exit 1; }
