import Foundation

public extension AttachmentRule {
    /// The written examples, one each. "花 → 私は友だちに花をあげる" loses its first half: an arrow from
    /// a word to a whole sentence around it explains nothing, unlike 高い → いちばん高い.
    var writtenExamples: [String] {
        example.components(separatedBy: " / ").map { example in
            let parts = example.components(separatedBy: " → ")
            guard parts.count == 2, parts[1].contains(parts[0]),
                  !parts[1].hasPrefix(parts[0]), !parts[1].hasSuffix(parts[0]) else { return example }
            return parts[1]
        }
    }

    /// The first word (from `offset` on) that this rule builds a pattern for. Each step also moves
    /// to the rule's next slot, so stepping through shows the past and negative too. A verb missing
    /// from a slot's `eligible` keys is skipped for that slot, so the volitional lesson never shows
    /// わかりましょう. Nil without slots, an ending or words.
    func example(from pool: [SlotSource], eligible: [GrammarSlot: Set<String>], offset: Int) -> (base: String, built: String)? {
        guard !pool.isEmpty, !slots.isEmpty, then != nil else { return nil }
        let ordered = slots.indices.map { slots[($0 + offset) % slots.count] }
        for step in 0..<pool.count {
            let word = pool[(offset + step) % pool.count]
            for slot in ordered {
                if let keys = eligible[slot], !keys.contains(word.stableKey) { continue }
                if let built = build(word, slot: slot), let base = word.form(for: slot) {
                    return (base, built)
                }
            }
        }
        return nil
    }
}
