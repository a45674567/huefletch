#pragma once
#include <CoreMIDI/CoreMIDI.h>

// Flatten MIDI 1 channel voice messages into a caller-owned, bounded buffer.
// Return capacity + 1 on overload so no partial gesture is sent to Lightroom.
size_t HFCopyMIDIWords(const MIDIEventList *list, uint32_t *out, size_t capacity);
