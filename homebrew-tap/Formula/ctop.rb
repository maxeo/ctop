# Homebrew formula for ctop - Top-like interface for container metrics
# https://github.com/maxeo/ctop
#
# After a new release, update:
#   1. version variable
#   2. SHA256 checksums from the release's sha256sums.txt

class Ctop < Formula
  desc "Top-like interface for container metrics"
  homepage "https://github.com/maxeo/ctop"
  version "0.8.19"
  license "MIT"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/maxeo/ctop/releases/download/v#{version}/ctop-#{version}-darwin-arm64"
      sha256 "6b3d5d8a37bae283e321200491f4a19abff2c80bd64896a49194254c2334bf94"

      def install
        bin.install "ctop-#{version}-darwin-arm64" => "ctop"
      end
    else
      url "https://github.com/maxeo/ctop/releases/download/v#{version}/ctop-#{version}-darwin-amd64"
      sha256 "9f83fc5ee661ec192801bdedf42c91432f6ec3bd649dc1c988545b0f8aa2d0bc"

      def install
        bin.install "ctop-#{version}-darwin-amd64" => "ctop"
      end
    end
  end

  on_linux do
    if Hardware::CPU.arm?
      url "https://github.com/maxeo/ctop/releases/download/v#{version}/ctop-#{version}-linux-arm64"
      sha256 "518a2db1c20fe36bc229e68a6a20f7d67e108d2737efff3ee748e49c29ac0cea"

      def install
        bin.install "ctop-#{version}-linux-arm64" => "ctop"
      end
    else
      url "https://github.com/maxeo/ctop/releases/download/v#{version}/ctop-#{version}-linux-amd64"
      sha256 "ef76edaead0edee4a283ea635f7eadb9498132b8fb823f2f4f4585dd9b60d178"

      def install
        bin.install "ctop-#{version}-linux-amd64" => "ctop"
      end
    end
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/ctop -v")
  end
end
