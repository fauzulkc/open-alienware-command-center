#!/bin/sh
# Alien Cockpit OSS (.deb): the group that may change thermal modes and fan boost, and the udev rule applied
# now rather than at the next boot. Nobody is added to the group: that is the person's choice.
set -e
if ! getent group alien-cockpit >/dev/null; then
    groupadd --system alien-cockpit || true
fi
if command -v udevadm >/dev/null 2>&1; then
    udevadm control --reload || true
    udevadm trigger --subsystem-match=hidraw --subsystem-match=hwmon --subsystem-match=platform-profile || true
fi
if command -v systemd-tmpfiles >/dev/null 2>&1; then
    systemd-tmpfiles --create /usr/lib/tmpfiles.d/alien-cockpit.conf || true
fi
echo "Alien Cockpit OSS: keyboard lighting works for the signed-in user now."
echo "  For thermal modes and fan boost:   sudo usermod -aG alien-cockpit \"\$USER\"   (then sign in again)"
echo "  For the boost key and key effects: sudo usermod -aG input \"\$USER\"           (read-only key presses)"
exit 0
