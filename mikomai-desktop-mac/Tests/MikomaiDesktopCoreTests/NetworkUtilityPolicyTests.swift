import Testing
@testable import MikomaiDesktopCore

@Suite
struct NetworkUtilityPolicyTests {
    @Test func recognizesPublicIPv4ButNotPrivateOrSpecialRanges() {
        for address in ["8.8.8.8", "1.1.1.1", "198.51.100.1"] {
            #expect(IPAddressPolicy.isGlobalIP(address))
        }
        for address in [
            "127.0.0.1", "10.0.0.1", "172.16.0.1", "172.31.255.255", "192.168.1.1",
            "169.254.10.10", "0.0.0.0", "224.0.0.1", "255.255.255.255"
        ] {
            #expect(!IPAddressPolicy.isGlobalIP(address))
        }
    }

    @Test func recognizesPublicIPv6ButNotLocalPrivateOrMulticastAddresses() {
        for address in ["2001:db8::1", "2001:4860:4860::8888"] {
            #expect(IPAddressPolicy.isGlobalIP(address))
        }
        for address in ["::1", "fe80::1", "fc00::1", "ff02::1"] {
            #expect(!IPAddressPolicy.isGlobalIP(address))
        }
    }

    @Test func rejectsInvalidAddresses() {
        for address in ["invalid-ip", "999.999.999.999", "256.0.0.1"] {
            #expect(!IPAddressPolicy.isGlobalIP(address))
        }
    }
}

