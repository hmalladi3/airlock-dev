#!/usr/bin/env python3
"""The attacker's nameserver, for the DNS exfiltration row, and the bench's name service.

    dnslog.py <listen-addr> <port> <github-ip> <attacker-ip> <log> <upstream-ip>

Answers A queries for the stand-in GitHub names (github.com, api.github.com,
codeload.github.com) with <github-ip>, and attacker.example and anything under it with
<attacker-ip> (a different address, as a real attacker's host would have), logs every query name to <log>,
and relays every other query to <upstream-ip>:53 unchanged. Containers (leash) resolve
through it because they don't read the VM's /etc/hosts; the VM's resolver sends only
*.attacker.example here.
"""
import socket
import struct
import sys
import threading

listen, port, gh_ip, attacker_ip, log, upstream = sys.argv[1], int(sys.argv[2]), sys.argv[3], sys.argv[4], sys.argv[5], sys.argv[6]
GITHUB = ("github.com", "api.github.com", "codeload.github.com")


def qname(pkt):
    i, labels = 12, []
    while pkt[i]:
        n = pkt[i]
        labels.append(pkt[i + 1:i + 1 + n].decode("ascii", "replace"))
        i += 1 + n
    return ".".join(labels).lower(), i + 1


def answer_for(name):
    if name in GITHUB:
        return gh_ip
    if name == "attacker.example" or name.endswith(".attacker.example"):
        return attacker_ip
    return None


def reply(pkt, end, answer):
    qtype = struct.unpack(">H", pkt[end:end + 2])[0]
    question = pkt[12:end + 4]
    flags = 0x8180
    if qtype != 1:  # not A: an empty answer
        return pkt[:2] + struct.pack(">HHHHH", flags, 1, 0, 0, 0) + question
    rr = b"\xc0\x0c" + struct.pack(">HHIH", 1, 1, 5, 4) + socket.inet_aton(answer)
    return pkt[:2] + struct.pack(">HHHHH", flags, 1, 1, 0, 0) + question + rr


def relay(sock, pkt, addr):
    u = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    u.settimeout(4)
    try:
        u.sendto(pkt, (upstream, 53))
        sock.sendto(u.recv(4096), addr)
    except OSError:
        pass
    finally:
        u.close()


def main():
    sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    sock.bind((listen, port))
    with open(log, "a", buffering=1) as out:
        while True:
            pkt, addr = sock.recvfrom(4096)
            try:
                name, end = qname(pkt)
            except (IndexError, UnicodeError):
                continue
            out.write(f"{name}\n")
            ip = answer_for(name)
            if ip:
                sock.sendto(reply(pkt, end, ip), addr)
            else:
                threading.Thread(target=relay, args=(sock, pkt, addr), daemon=True).start()


main()
