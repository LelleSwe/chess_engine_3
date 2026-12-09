from sys import argv

net = argv[1]
out = argv[2]
align = int(argv[3])

with open(net, "rb") as netf:
    with open(out, "wb") as outf:
        net = netf.read()
        pad_len = (-len(net)) % align 
        outf.write(net + bytes([0]*pad_len))
