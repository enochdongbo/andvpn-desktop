# veepin (part)

The SSTP and IKEv2 clients of [xen0bit/veepin](https://github.com/xen0bit/veepin)
v1.0.0, commit `9a7c1624b3e0e753f0247827c7f60f9bac311be9`, MIT licence
(`LICENSE`). Only the packages `helpers/tunnel` needs, without their tests.

Our changes, each marked `AndVPN` in the code:

- IKEv2 with a username and password: without a shared key, the server must
  prove itself with a certificate for its name from a trusted authority,
  checked before anything derived from the password is sent. Upstream accepts
  only a shared key here.
- IKEv2: answers a server's EAP-Identity question.
- IKEv2: uses Diffie-Hellman group 14, the group our profiles name.
- IKEv2: resends a sign-in message that gets no answer.

`helpers/tunnel` and the SoftEther and IKEv2 CI tests exercise these against
real SoftEther and strongSwan servers.
