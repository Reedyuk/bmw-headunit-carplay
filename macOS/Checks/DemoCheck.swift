import Foundation

@main struct DemoCheck {
    static func main() {
        var s = DemoSession()
        precondition(s.phase == .disconnected && s.log.isEmpty)
        s.check(); s.beginInstall(); s.remove()
        precondition(s.phase == .disconnected, "actions before connecting are ignored")

        s.connect(); s.beginInstall()
        precondition(s.phase == .connected, "no install before a check")
        s.check()
        precondition(s.phase == .ready)

        s.beginInstall()
        for _ in 0..<(DemoSession.steps.count - 1) { s.advance() }
        precondition(s.canInterrupt && s.phase != .installed, "not installed before every step completes")
        s.interrupt()
        precondition(s.phase == .interrupted(step: DemoSession.steps.count - 1))
        precondition(!s.canRemove && s.phase != .installed, "a lost connection is never success")
        s.advance()
        precondition(s.canRecover, "advance is ignored while interrupted")
        s.recover()
        precondition(s.phase == .ready, "recovery re-checks before any retry")

        s.beginInstall()
        for _ in 0..<DemoSession.steps.count { s.advance() }
        precondition(s.phase == .installed && s.status == "Installed and verified")
        s.remove()
        precondition(s.phase == .removed && s.canCheck)
        s.check()
        precondition(s.canInstall)

        s.disconnect()
        precondition(s == DemoSession(), "disconnect leaves no state")
        precondition(DemoSession.banner.contains("no device is contacted"))
        print("demo ok")
    }
}
