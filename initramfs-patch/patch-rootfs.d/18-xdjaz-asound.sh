#!/usr/bin/env bash
# SPDX-License-Identifier: MIT OR Apache-2.0
# Patch 18: the XDJ-AZ's ALSA devices on card 0.
#
# EP147 opens two ALSA devices at start and retries every 2 s until both open;
# its window stays empty until then:
#   - output "outs", 10 channels of S32_LE at 44.1 kHz. Channels 0-7 are the
#     four decks in pairs, before the mixer; 8 and 9 carry nothing. The
#     firmware's asound.conf binds them to its D810 card, which the guest
#     does not have.
#   - input "default", 2 channels.
# This asound.conf routes "outs" to card 0 (virtio_snd, or snd-dummy when
# audio is off) with the four deck pairs summed to stereo, and serves the
# input from the null plugin, since virtio_snd has no capture stream. No
# fader, trim or master level applies: on the deck the DSP mixes after this
# stream.
set -euo pipefail
: "${ROOTFS:?ROOTFS must be set by dispatcher}"
: "${APP_SLUG:?APP_SLUG must be set by dispatcher}"

if [[ "$APP_SLUG" != xdjaz ]]; then
    echo "  -> not an XDJ-AZ; /etc/asound.conf left as shipped"
    exit 0
fi

cat > "$ROOTFS/etc/asound.conf" << 'CONFEOF'
# Written by patch 18: EP147's devices on card 0.
pcm.outs {
	type route
	slave {
		pcm "plughw:0,0"
		channels 2
	}
	ttable.0.0 1
	ttable.1.1 1
	ttable.2.0 1
	ttable.3.1 1
	ttable.4.0 1
	ttable.5.1 1
	ttable.6.0 1
	ttable.7.1 1
	ttable.9.1 0
	hint.description "The four decks summed to card 0"
}

pcm.!default {
	type asym
	playback.pcm "plughw:0,0"
	capture.pcm "silence"
}

pcm.silence {
	type null
}
CONFEOF
chmod 644 "$ROOTFS/etc/asound.conf"

echo "  -> /etc/asound.conf: outs and default on card 0"
