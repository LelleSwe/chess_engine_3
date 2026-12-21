gen = "echo \"datagen positions 1 softnodes 5000 hardnodes 8000000 out datagen/test/test{}.vf book ../UHO_Lichess_4852_v1.epd threads 1 adj_draw 32 6 10 adj_win 0 2 30000\n\" | ./target/release/chess_engine_3"
verif = "echo \"viristat datagen/test/test{}.vf\nquit\" | ./target/release/chess_engine_3"
for i in range(25):
    print(gen.format(i))
    print(verif.format(i))


