package loginvpn

import "crypto/x509"

// testRoots is nil in the app: the system decides which certificates to trust.
// Only the interop tests set it, to their own throwaway authority.
var testRoots *x509.CertPool
