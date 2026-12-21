import SwiftUI

extension View {
    /// The system handles hover delay, positioning, contrast and VoiceOver help.
    func themedTooltip(_ text: String?) -> some View {
        help(Text(text ?? ""))
    }
}
