import AppKit
import Foundation
import Testing
@testable import ClaudiaPet

// MARK: - wire decoding

@Suite struct WireTests {
    @Test func version1SnapshotHasNoUsage() throws {
        let json = #"{"type":"state","protocol":1,"mood":"idle","headline":"Idle","focus_session":null,"sessions":[],"prompts":[],"dnd":false}"#
        let s = try Wire.decoder.decode(StateSnapshot.self, from: Data(json.utf8))
        #expect(s.usage == nil)
        #expect(s.mood == .idle)
    }

    @Test func usageDecodes() throws {
        let json = #"""
        {"protocol":2,"mood":"idle","headline":"Claude usage limit reached","focus_session":null,"sessions":[],"prompts":[],"dnd":false,
         "usage":{"five_hour":{"used_percent":100,"resets_at":1800000000},"seven_day":{"used_percent":12.5,"resets_at":null},
                  "spend":null,"exhausted":{"limit":"five_hour","since_ms":5,"resets_at":1800000000,"auto_resume":true},"updated_at_ms":7,
                  "source":"claude_code"}}
        """#
        let s = try Wire.decoder.decode(StateSnapshot.self, from: Data(json.utf8))
        let u = try #require(s.usage)
        #expect(u.windows.map(\.id) == ["five_hour", "seven_day"])
        #expect(u.exhausted?.resetDate == Date(timeIntervalSince1970: 1_800_000_000))
        #expect(UsageFormat.summary(u) == "5-hour 100% · 7-day 13%")
        #expect(u.source == "claude_code")
        #expect(u.sourceDescription?.hasPrefix("From Claude Code, ") == true)
    }
}

// MARK: - usage alerts

private func usage(five: Double?, reset: UInt64 = 1000, seven: Double? = nil, exhaustedSince: UInt64? = nil) -> Usage {
    Usage(
        fiveHour: five.map { UsageWindow(usedPercent: $0, resetsAt: reset) },
        sevenDay: seven.map { UsageWindow(usedPercent: $0, resetsAt: 9000) },
        spend: nil,
        exhausted: exhaustedSince.map { Exhaustion(limit: "unknown", sinceMs: $0, resetsAt: nil, autoResume: true) },
        updatedAtMs: 1
    )
}

@Suite struct UsageAlertTests {
    let settings = UsageAlertSettings()  // 80 / 95

    @Test func firesOncePerLevel() {
        var s = UsageAlertState()
        #expect(s.evaluate(usage(five: 50), settings: settings).isEmpty)
        #expect(s.evaluate(usage(five: 81), settings: settings).map(\.level) == [.warn])
        #expect(s.evaluate(usage(five: 85), settings: settings).isEmpty, "same level, same period")
        #expect(s.evaluate(usage(five: 96), settings: settings).map(\.level) == [.critical])
        #expect(s.evaluate(usage(five: 99), settings: settings).isEmpty)
    }

    @Test func newPeriodOrDropAlertsAgain() {
        var s = UsageAlertState()
        _ = s.evaluate(usage(five: 90, reset: 1000), settings: settings)
        // Window reset: a new period alerts again.
        #expect(s.evaluate(usage(five: 90, reset: 2000), settings: settings).count == 1)
        // Fell below the warning, then rose again.
        _ = s.evaluate(usage(five: 10, reset: 2000), settings: settings)
        #expect(s.evaluate(usage(five: 82, reset: 2000), settings: settings).count == 1)
        // Critical, back to warn, critical again.
        _ = s.evaluate(usage(five: 97, reset: 2000), settings: settings)
        #expect(s.evaluate(usage(five: 90, reset: 2000), settings: settings).isEmpty)
        #expect(s.evaluate(usage(five: 97, reset: 2000), settings: settings).map(\.level) == [.critical])
    }

    @Test func windowsAreIndependent() {
        var s = UsageAlertState()
        let a = s.evaluate(usage(five: 85, seven: 96), settings: settings)
        #expect(a.map(\.window) == ["five_hour", "seven_day"])
        #expect(a.map(\.level) == [.warn, .critical])
    }

    @Test func exhaustionOncePerEpisode() {
        var s = UsageAlertState()
        #expect(s.evaluate(usage(five: nil, exhaustedSince: 5000), settings: settings).map(\.level) == [.exhausted])
        #expect(s.evaluate(usage(five: nil, exhaustedSince: 5000), settings: settings).isEmpty)
        _ = s.evaluate(usage(five: nil), settings: settings)
        #expect(s.evaluate(usage(five: nil, exhaustedSince: 90_000), settings: settings).count == 1)
    }

    @Test func disabledSendsNothing() {
        var s = UsageAlertState()
        var off = settings
        off.enabled = false
        #expect(s.evaluate(usage(five: 99, exhaustedSince: 1), settings: off).isEmpty)
        #expect(s.evaluate(nil, settings: settings).isEmpty)
    }

    @Test func customThresholds() {
        var s = UsageAlertState()
        let custom = UsageAlertSettings(enabled: true, warnPercent: 50, criticalPercent: 70)
        #expect(s.evaluate(usage(five: 55), settings: custom).map(\.level) == [.warn])
        #expect(s.evaluate(usage(five: 71), settings: custom).map(\.level) == [.critical])
    }
}

// MARK: - sprites

@Suite @MainActor struct SpriteTests {
    let sheet = SpriteSheet.shared

    @Test func exhaustedLookWins() {
        #expect(sheet.animationName(mood: .idle, activity: nil, exhausted: true) == "usage_exhausted")
        #expect(sheet.animationName(mood: .working, activity: "edit") == "work.edit")
        #expect(sheet.animationName(mood: .error, activity: nil) == "error")
    }

    @Test func headroom() {
        // Idle draws nothing above the body; needs-input jumps with a "!".
        #expect(sheet.emptyRowsAbove("idle") == 12)
        #expect(sheet.emptyRowsAbove("needs_input") < 4)
        #expect(sheet.emptyRowsAbove("usage_exhausted") > sheet.emptyRowsAbove("needs_input"))
        #expect(sheet.emptyRowsAbove("no such animation") == 0)
    }
}

// MARK: - panel geometry

@Suite @MainActor struct PanelGeometryTests {
    let screen = NSRect(x: 0, y: 40, width: 1440, height: 860)  // visible frame (Dock below)

    @Test func trailingAnchorKeepsTheCrabCorner() {
        let f = PetPanel.frame(anchor: NSPoint(x: 1400, y: 80), size: CGSize(width: 200, height: 150),
                               leading: false, visible: screen)
        #expect(f.maxX == 1400 && f.minY == 80)
        // Growing content keeps the same corner: the crab doesn't move.
        let g = PetPanel.frame(anchor: NSPoint(x: 1400, y: 80), size: CGSize(width: 380, height: 420),
                               leading: false, visible: screen)
        #expect(g.maxX == 1400 && g.minY == 80)
    }

    @Test func leadingAnchor() {
        let f = PetPanel.frame(anchor: NSPoint(x: 30, y: 80), size: CGSize(width: 200, height: 150),
                               leading: true, visible: screen)
        #expect(f.minX == 30 && f.minY == 80)
    }

    @Test func clampedOnScreen() {
        // Anchor below the Dock and too close to the right edge.
        let f = PetPanel.frame(anchor: NSPoint(x: 1500, y: 10), size: CGSize(width: 200, height: 150),
                               leading: false, visible: screen)
        #expect(f.maxX == screen.maxX && f.minY == screen.minY)
        // Tall card near the top stays inside.
        let g = PetPanel.frame(anchor: NSPoint(x: 700, y: 800), size: CGSize(width: 300, height: 400),
                               leading: true, visible: screen)
        #expect(g.maxY == screen.maxY)
    }
}
