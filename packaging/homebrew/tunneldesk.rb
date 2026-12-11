cask "tunneldesk" do
  version "0.2.0"
  sha256 :no_check # Replace with the universal DMG SHA-256 from SHA256SUMS.txt on release

  url "https://github.com/jz35/Tunnel-Desk/releases/download/v#{version}/TunnelDesk_#{version}_universal.dmg"
  name "TunnelDesk"
  desc "Share your local proxy with remote Linux servers over SSH reverse tunnels"
  homepage "https://github.com/jz35/Tunnel-Desk"

  livecheck do
    url :url
    strategy :github_latest
  end

  depends_on macos: ">= :catalina"

  app "TunnelDesk.app"

  zap trash: [
    "~/Library/Application Support/com.tunneldesk.desktop",
    "~/Library/Caches/com.tunneldesk.desktop",
    "~/Library/Preferences/com.tunneldesk.desktop.plist",
    "~/Library/Saved Application State/com.tunneldesk.desktop.savedState",
  ]

  caveats <<~EOS
    TunnelDesk open-source builds are currently unsigned/unnotarized.
    If macOS Gatekeeper blocks the first launch, run:
      xattr -cr /Applications/TunnelDesk.app
  EOS
end
