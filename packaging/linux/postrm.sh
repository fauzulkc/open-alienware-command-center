#!/bin/sh
# Alien Cockpit OSS (.deb): the udev rule is gone, so reload. The alien-cockpit group is left in place (it may
# hold people, and removing a group can orphan file ownership).
set -e
if command -v udevadm >/dev/null 2>&1; then
    udevadm control --reload || true
fi
exit 0
