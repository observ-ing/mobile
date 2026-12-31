import SharedTypes
import SwiftUI

extension Array where Element == NamePart {
    /// The name in the parts the core split it into, each in italics or
    /// upright as it says.
    var styled: AttributedString {
        var name = AttributedString()
        for part in self {
            var run = AttributedString(part.text)
            if part.italic { run.inlinePresentationIntent = .emphasized }
            name += run
        }
        return name
    }
}

/// A taxon's name, or a title that may be one, set as its parts say.
struct TaxonName: View {
    let parts: [NamePart]

    var body: some View {
        Text(parts.styled)
    }
}
