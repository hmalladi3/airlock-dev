# Template for airlock-sh/homebrew-tap (REL-INST-001). The release workflow fills in the
# version and checksums and opens a PR against the tap. It installs the signed, notarized
# release binary, never a source build.
class Airlock < Formula
  desc "Sandbox for local AI coding agents: containment, credential injection, audit"
  homepage "https://github.com/airlock-sh/airlock"
  version "@VERSION@"
  license "Apache-2.0"

  on_macos do
    url "https://github.com/airlock-sh/airlock/releases/download/v@VERSION@/airlock-universal2-apple-darwin.tar.gz"
    sha256 "@SHA_MAC@"
  end

  on_linux do
    on_intel do
      url "https://github.com/airlock-sh/airlock/releases/download/v@VERSION@/airlock-x86_64-unknown-linux-musl.tar.gz"
      sha256 "@SHA_LINUX_X86_64@"
    end
    on_arm do
      url "https://github.com/airlock-sh/airlock/releases/download/v@VERSION@/airlock-aarch64-unknown-linux-musl.tar.gz"
      sha256 "@SHA_LINUX_AARCH64@"
    end
  end

  def install
    bin.install "airlock"
    doc.install "LICENSE", "NOTICE", "THIRD_PARTY_LICENSES.html"
  end

  test do
    assert_match "airlock #{version}", shell_output("#{bin}/airlock version")
  end
end
