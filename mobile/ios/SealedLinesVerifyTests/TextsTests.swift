import Foundation
import Testing

@testable import SealedLinesVerify

/// `contract/codes.txt`: cada código que el núcleo puede enviar tiene su texto.
@Suite("Texto de cada código del núcleo")
struct TextsTests {
    private static let codes: [(kind: String, code: String)] = Fixtures.contract("codes.txt")
        .split(whereSeparator: \.isNewline)
        .compactMap { line in
            let words = line.split(separator: " ")
            return words.count == 2 ? (String(words[0]), String(words[1])) : nil
        }

    @Test func contractListsEveryKindOfCode() {
        #expect(Self.codes.count >= 26)
        #expect(Set(Self.codes.map(\.kind)) == ["rejected", "notice", "unsupported"])
    }

    @Test func everyCodeOfTheCoreHasItsOwnText() {
        var keys: [TextKey] = []
        for (kind, code) in Self.codes {
            switch kind {
            case "rejected":
                #expect(Texts.rejection(code) != .rejectUnknown, "\(code)")
                keys.append(Texts.rejection(code))
            case "notice":
                #expect(Texts.notice(code) != .noticeUnknown, "\(code)")
                keys.append(Texts.notice(code))
            default:
                #expect(Texts.unsupported(code) != .unsupportedOther, "\(code)")
                keys.append(Texts.unsupported(code))
            }
        }
        #expect(Set(keys).count == keys.count, "Dos códigos comparten texto")
    }

    @Test func keysAreTheNamesOfTheAndroidStrings() {
        for (kind, code) in Self.codes where kind != "unsupported" {
            let key = kind == "rejected" ? Texts.rejection(code) : Texts.notice(code)
            #expect(key.rawValue == (kind == "rejected" ? "reject_" : "notice_") + code.lowercased())
        }
        #expect(Texts.unsupported("grant").rawValue == "unsupported_grant")
    }

    @Test func unknownCodesHaveAGenericTextNeverAnEmptyOne() {
        #expect(Texts.rejection("PROTO_NUEVO") == .rejectUnknown)
        #expect(Texts.rejection("") == .rejectUnknown)
        #expect(Texts.notice("QR_NUEVO") == .noticeUnknown)
        #expect(Texts.unsupported("otro") == .unsupportedOther)
    }

    @Test func comparisonAndHomeNoticesHaveTheirTexts() {
        #expect(Texts.comparison(.none) == nil)
        #expect(Texts.comparison(Comparison(status: .matched, code: "")) == .compareMatched)
        #expect(Texts.comparison(Comparison(status: .unavailable, code: "")) == .compareUnavailable)
        #expect(
            Texts.comparison(Comparison(status: .mismatch, code: "PROTO_COMPARE_MISMATCH"))
                == .rejectProtoCompareMismatch)
        #expect(Texts.comparison(.failed(BoundaryCode.unreadable)) == .rejectMobileUnreadable)
        #expect(Texts.comparison(.failed(BoundaryCode.internal)) == .rejectMobileInternal)
        #expect(Texts.home(.none) == nil)
        #expect(Texts.home(.working) == .working)
        #expect(Texts.home(.fileUnreadable) == .fileUnreadable)
        #expect(Texts.home(.cameraDenied) == .cameraDenied)
        #expect(Texts.home(.cameraUnavailable) == .cameraUnavailable)
    }

    @Test func textKeysAreUnique() {
        #expect(Set(TextKey.allCases.map(\.rawValue)).count == TextKey.allCases.count)
    }
}
