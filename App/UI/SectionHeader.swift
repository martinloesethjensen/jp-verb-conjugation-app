import SwiftUI

/// A detail page's section heading, optionally with a glyph, and optionally with a trailing view
/// on the right (a muted hint, or a "See all" button).
struct SectionHeader<Trailing: View>: View {
    let title: String
    var systemImage: String?
    let trailing: Trailing
    @Environment(\.palette) private var palette
    @Environment(\.dynamicTypeSize) private var typeSize

    init(_ title: String, systemImage: String? = nil, @ViewBuilder trailing: () -> Trailing) {
        self.title = title
        self.systemImage = systemImage
        self.trailing = trailing()
    }

    var body: some View {
        // A long title wraps at its words and the trailing view stays at the end of the first
        // line; at accessibility sizes the trailing view moves under the title instead.
        if typeSize.isAccessibilitySize {
            VStack(alignment: .leading, spacing: 4) {
                label
                trailing
            }
        } else {
            HStack(alignment: .firstTextBaseline) {
                label
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: .infinity, alignment: .leading)
                trailing.fixedSize()
            }
        }
    }

    private var label: some View {
        Label {
            Text(title)
        } icon: {
            if let systemImage { Image(systemName: systemImage) }
        }
        .font(.title3.weight(.semibold))
        .foregroundStyle(palette.ink)
        .accessibilityAddTraits(.isHeader)
    }
}

extension SectionHeader where Trailing == EmptyView {
    init(_ title: String, systemImage: String? = nil) {
        self.init(title, systemImage: systemImage) { EmptyView() }
    }
}
