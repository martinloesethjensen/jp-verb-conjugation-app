import SwiftUI
import VerbKit

/// Who gives to whom, in the giving and receiving lessons: pick a verb and a person, and see which
/// way the gift (or favour) goes. The subject is the filled name, so くれる and もらう differ only in
/// the fill, not in the arrow.
struct GivingDiagram: View {
    @State private var scene: GivingScene

    @Environment(\.palette) private var palette
    @Environment(\.dynamicTypeSize) private var typeSize

    init(kind: GivingScene.Kind) {
        _scene = State(initialValue: GivingScene(kind: kind, verb: .ageru, person: .me))
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            SectionHeader("Who gives to whom")
            VStack(alignment: .leading, spacing: 14) {
                chips("Verb", GivingScene.Verb.allCases, selected: scene.verb, title: title(of:)) { scene.verb = $0 }
                chips("Person", GivingScene.Person.allCases, selected: scene.person, title: \.name) { scene.person = $0 }
                picture
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel(spokenPicture)
                JapaneseText(caption)
                    .font(.subheadline)
                    .foregroundStyle(palette.ink)
                if let sentence = scene.sentence {
                    VStack(alignment: .leading, spacing: 4) {
                        JapaneseText(sentence, emphasizing: scene.emphasis)
                            .font(.sentence(.title3))
                            .foregroundStyle(palette.ink)
                        Text(english)
                            .font(.subheadline)
                            .foregroundStyle(palette.muted)
                    }
                    .accessibilityElement(children: .combine)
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
                    FilterChip(title(option), isOn: option == selected)
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(option == selected ? .isSelected : [])
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(label)
    }

    // MARK: Picture

    /// The two people with the arrow between them, stacked at accessibility sizes.
    @ViewBuilder
    private var picture: some View {
        if typeSize.isAccessibilitySize {
            VStack(spacing: 10) { person; arrow(vertical: true); partner }
                .frame(maxWidth: .infinity)
        } else {
            HStack(spacing: 8) {
                person.frame(maxWidth: .infinity)
                arrow(vertical: false).frame(width: 64)
                partner.frame(maxWidth: .infinity)
            }
        }
    }

    private var person: some View {
        side(scene.person.isMySide ? "me and my family" : "another person", name: scene.person.name,
             particle: scene.personParticle, gives: scene.personGives, isSubject: scene.personIsSubject)
            .overlay {
                if scene.person.isMySide {
                    RoundedRectangle(cornerRadius: 14)
                        .strokeBorder(palette.muted, style: StrokeStyle(lineWidth: 1, dash: [4, 3]))
                }
            }
    }

    private var partner: some View {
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
            if scene.isPossible {
                VStack(spacing: 0) {
                    Text(particle).font(.headline).foregroundStyle(palette.ink)
                    Text(gives ? "gives" : "receives").font(.caption).foregroundStyle(palette.muted)
                }
            }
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
                Group {
                    switch scene.kind {
                    case .gift: Image(systemName: "gift").font(.body)
                    case .favour: Text("help").font(.caption)
                    }
                }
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

    private func title(of verb: GivingScene.Verb) -> String {
        (scene.kind == .favour ? "〜て" : "") + verb.dictionaryForm
    }

    private var caption: String {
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
        return "\(title(of: scene.verb)): \(giver) gives, \(receiver) receives"
    }

    private var english: String {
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
    ScrollView { GivingDiagram(kind: .gift).padding() }
}

#Preview("Favour") {
    ScrollView { GivingDiagram(kind: .favour).padding() }
}
