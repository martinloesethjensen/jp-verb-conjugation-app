import SwiftUI

extension Binding {
    /// A list's selection that survives a filter. A link can open an item the list's filter hides;
    /// the list then clears a selection it doesn't show, which would leave an empty detail page, so
    /// that clear is ignored. `shown` is what the list shows now.
    func keptWhileHidden<Item: Identifiable>(from shown: [Item]) -> Binding<Item?> where Value == Item? {
        Binding<Item?>(
            get: { wrappedValue },
            set: { new in
                if new == nil, let current = wrappedValue, !shown.contains(where: { $0.id == current.id }) { return }
                wrappedValue = new
            }
        )
    }
}
