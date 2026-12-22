#include "MIDIWords.h"

size_t HFCopyMIDIWords(const MIDIEventList *list, uint32_t *out, size_t capacity) {
    // UMP message length in 32-bit words, indexed by message type. Never
    // interpret a word inside an unrelated message as a controller event.
    static const uint8_t length[16] = {1,1,1,2,2,4,1,1,2,2,2,3,3,4,4,4};
    if (!list || !out || list->protocol != kMIDIProtocol_1_0) return 0;
    if (list->numPackets > 128) return capacity + 1;
    size_t count = 0;
    const MIDIEventPacket *p = list->packet;
    for (UInt32 k = 0; k < list->numPackets; k++) {
        if (p->wordCount > 64) return capacity + 1;
        for (UInt32 i = 0; i < p->wordCount;) {
            const uint32_t word = p->words[i];
            const unsigned type = word >> 28;
            if (length[type] > p->wordCount - i) return capacity + 1;
            if (type == 2) {
                const unsigned status = (word >> 20) & 15;
                if (status == 8 || status == 9 || status == 11) {
                    if (count == capacity) return capacity + 1;
                    out[count++] = word;
                }
            }
            i += length[type];
        }
        p = MIDIEventPacketNext(p);
    }
    return count;
}
