import SwiftUI
import VerbKit

/// Who gives to whom, in the giving and receiving lessons: pick a verb and a person, and see which
/// way the gift (or favour) goes. The subject is the filled name, so くれる and もらう differ only in
/// the fill, not in the arrow.
struct GivingDiagram: View {
    let kind: GivingScene.Kind
    /// The verb picked, as its dictionary form: the same choice as the formula card's ending.
    @Binding var ending: String?
    @State private var person = GivingScene.Person.me

    @Environment(\.palette) private var palette
    @Environment(\.dynamicTypeSize) private var typeSize

    private var verb: GivingScene.Verb {
        GivingScene.Verb.allCases.first { $0.dictionaryForm == ending } ?? .ageru
    }

    private var scene: GivingScene { GivingScene(kind: kind, verb: verb, person: person) }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            SectionHeader(kind == .gift ? "Who gives to whom" : "Who helps whom")
            VStack(alignment: .leading, spacing: 14) {
                chips("Verb", GivingScene.Verb.allCases, selected: scene.verb, title: title(of:)) { ending = $0.dictionaryForm }
                chips("Person", GivingScene.Person.allCases, selected: scene.person, title: \.name) { person = $0 }
                picture
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel(spokenPicture)
                // As tall as the tallest choice, so the page below stays put while the chips are tapped.
                ZStack(alignment: .topLeading) {
                    ForEach(GivingScene.Person.allCases, id: \.self) { person in
                        ForEach(GivingScene.Verb.allCases, id: \.self) { verb in
                            words(GivingScene(kind: kind, verb: verb, person: person)).hidden()
                        }
                    }
                    words(scene)
                }
            }
            .paperCard(cornerRadius: 14)
        }
    }

    private func chips<Option: Hashable>(
        _ label: String, _ options: [Option], selected: Option,
        title: @escaping (Option) -> String, pick: @escaping (Option) -> Void
    ) -> some View {
        WrappingFlowLayout(spacing: 8, centersRows: true) {
            ForEach(options, id: \.self) { option in
                Button { pick(option) } label: {
                    FilterChip(title(option), isOn: option == selected, matchesFuriganaHeight: true)
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(option == selected ? .isSelected : [])
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(label)
    }

    /// What the picture means, and the sentence for it when the verb allows one.
    private func words(_ scene: GivingScene) -> some View {
        VStack(alignment: .leading, spacing: 14) {
            if let sentence = scene.sentence {
                VStack(alignment: .leading, spacing: 4) {
                    JapaneseText(sentence, emphasizing: scene.emphasis)
                        .font(.sentence(.title3))
                        .foregroundStyle(palette.ink)
                    Text(english(scene))
                        .font(.subheadline)
                        .foregroundStyle(palette.muted)
                }
                .accessibilityElement(children: .combine)
            }
            JapaneseText(caption(scene))
                .font(.subheadline)
                .foregroundStyle(palette.ink)
        }
    }

    // MARK: Picture

    /// The two people with the arrow between them, stacked at accessibility sizes.
    @ViewBuilder
    private var picture: some View {
        if typeSize.isAccessibilitySize {
            VStack(spacing: 10) { personSide; arrow(vertical: true); partnerSide }
                .frame(maxWidth: .infinity)
        } else {
            HStack(spacing: 8) {
                personSide.frame(maxWidth: .infinity)
                arrow(vertical: false).frame(width: 64)
                partnerSide.frame(maxWidth: .infinity)
            }
        }
    }

    private var personSide: some View {
        side(scene.person.isMySide ? "me and my family" : "another person", name: scene.person.name,
             particle: scene.personParticle, gives: scene.personGives, isSubject: scene.personIsSubject)
            .overlay {
                if scene.person.isMySide {
                    RoundedRectangle(cornerRadius: 14)
                        .strokeBorder(palette.muted, style: StrokeStyle(lineWidth: 1, dash: [4, 3]))
                }
            }
    }

    private var partnerSide: some View {
        side("another person", name: GivingScene.partner,
             particle: scene.partnerParticle, gives: !scene.personGives, isSubject: !scene.personIsSubject)
    }

    private func side(_ place: String, name: String, particle: String, gives: Bool, isSubject: Bool) -> some View {
        let filled = isSubject && scene.isPossible
        return VStack(spacing: 8) {
            Text(place)
                .font(.caption)
                .foregroundStyle(palette.muted)
                .multilineTextAlignment(.center)
            JapaneseText(name)
                .font(.headword(.headline))
                .foregroundStyle(filled ? palette.onButton : palette.ink)
                .padding(.horizontal, 10)
                .padding(.vertical, 8)
                .frame(minWidth: 52, minHeight: 48)
                .background(filled ? palette.button : palette.card, in: .rect(cornerRadius: 12))
                .overlay { RoundedRectangle(cornerRadius: 12).strokeBorder(palette.ink, lineWidth: 1.5) }
            // Kept in the layout when hidden, so an impossible pair doesn't shrink the picture.
            VStack(spacing: 0) {
                Text(particle).font(.headline).foregroundStyle(palette.ink)
                Text(role(gives: gives)).font(.caption).foregroundStyle(palette.muted)
            }
            .opacity(scene.isPossible ? 1 : 0)
        }
        .padding(.horizontal, 4)
        .padding(.vertical, 10)
        .frame(maxWidth: .infinity)
    }

    /// The gift or favour over its arrow; a cross when the verb can't describe these two people.
    @ViewBuilder
    private func arrow(vertical: Bool) -> some View {
        if scene.isPossible {
            VStack(spacing: 6) {
                // The flowers, or the Japanese lesson the favour sentences are about.
                Image(systemName: kind == .gift ? "gift" : "character.book.closed.ja")
                    .font(.body)
                    .foregroundStyle(palette.ink)
                GivingArrow(vertical: vertical)
                    .stroke(palette.ink, style: StrokeStyle(lineWidth: 2, lineCap: .round, lineJoin: .round))
                    .frame(width: vertical ? 14 : nil, height: vertical ? 36 : 14)
                    .rotationEffect(.degrees(scene.personGives ? 0 : 180))
            }
        } else {
            Image(systemName: "xmark")
                .font(.title2.weight(.semibold))
                .foregroundStyle(palette.mark)
        }
    }

    // MARK: Words

    private func role(gives: Bool) -> String {
        switch kind {
        case .gift: gives ? "gives" : "receives"
        case .favour: gives ? "teaches" : "learns"
        }
    }

    private func title(of verb: GivingScene.Verb) -> String {
        (scene.kind == .favour ? "〜て" : "") + verb.dictionaryForm
    }

    private func caption(_ scene: GivingScene) -> String {
        guard scene.isPossible else {
            return "\(title(of: .kureru)) only comes to me or my family. Between two other people, use \(title(of: .ageru)) or \(title(of: .morau))."
        }
        let direction = switch scene.person {
        case .me, .boku, .ore: scene.personGives ? "Away from me." : "Towards me."
        case .family: scene.personGives ? "Away from my family." : "Towards my family."
        case .other: "Between two other people."
        }
        let tone = switch scene.person {
        case .boku: " ぼく is a softer \"I\", used mostly by boys and men."
        case .ore: " おれ is a casual, rougher \"I\", used mostly by men, so the verb is casual too."
        case .me, .family, .other: ""
        }
        return direction + (scene.verb == .morau ? " The receiver is the subject." : " The giver is the subject.") + tone
    }

    private var spokenPicture: String {
        guard scene.isPossible else { return "\(scene.person.name), \(GivingScene.partner)" }
        let (giver, receiver) = scene.personGives
            ? (scene.person.name + scene.personParticle, GivingScene.partner + scene.partnerParticle)
            : (GivingScene.partner + scene.partnerParticle, scene.person.name + scene.personParticle)
        return "\(title(of: scene.verb)): \(giver) \(role(gives: true)), \(receiver) \(role(gives: false))"
    }

    private func english(_ scene: GivingScene) -> String {
        let subject = switch scene.person {
        case .me, .boku, .ore: "I"
        case .family: "My little sister"
        case .other: "Maria"
        }
        let object = scene.person.isMe ? "me" : "my little sister"
        return switch (scene.kind, scene.verb) {
        case (.gift, .ageru): "\(subject) gave Tanaka flowers."
        case (.gift, .kureru): "Tanaka gave \(object) flowers."
        case (.gift, .morau): "\(subject) got flowers from Tanaka."
        case (.favour, .ageru): "\(subject) taught Tanaka Japanese."
        case (.favour, .kureru): "Tanaka taught \(object) Japanese."
        case (.favour, .morau): "\(subject) got Tanaka to teach \(scene.person.isMe ? "me" : "her") Japanese."
        }
    }
}

/// A plain arrow along its longer side, pointing right (or down).
private struct GivingArrow: Shape {
    let vertical: Bool

    func path(in rect: CGRect) -> Path {
        var path = Path()
        if vertical {
            path.move(to: CGPoint(x: rect.midX, y: rect.minY))
            path.addLine(to: CGPoint(x: rect.midX, y: rect.maxY))
            path.move(to: CGPoint(x: rect.midX - 6, y: rect.maxY - 8))
            path.addLine(to: CGPoint(x: rect.midX, y: rect.maxY))
            path.addLine(to: CGPoint(x: rect.midX + 6, y: rect.maxY - 8))
        } else {
            path.move(to: CGPoint(x: rect.minX, y: rect.midY))
            path.addLine(to: CGPoint(x: rect.maxX, y: rect.midY))
            path.move(to: CGPoint(x: rect.maxX - 8, y: rect.midY - 6))
            path.addLine(to: CGPoint(x: rect.maxX, y: rect.midY))
            path.addLine(to: CGPoint(x: rect.maxX - 8, y: rect.midY + 6))
        }
        return path
    }
}

#Preview("Gift") {
    ScrollView { GivingDiagram(kind: .gift, ending: .constant(nil)).padding() }
}

#Preview("Favour") {
    ScrollView { GivingDiagram(kind: .favour, ending: .constant("くれる")).padding() }
}
