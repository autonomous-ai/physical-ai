ROW | pai-light | 110 of 120 | virtual 120, lamp 0 | kinds: steady 50/50, breathe 20/20, candle 20/20, pulse 20/30, each with movement and speech | build 9ae03697d5

# Virtual lamp ring count

**All 120 requests matched both ring receipts. Ten level-5 pulses had no visible pulse.** Every seed finished with a verdict. There were 110 passes on the light check and 108 passes across all scene checks.

The test used [first/build-3-d at 9ae03697d5](https://github.com/autonomous-ai/physical-ai/commit/9ae03697d5b579cfa253c3e16a971c87c2af6790). The [one-time build](https://github.com/autonomous-ai/physical-ai/actions/runs/51824235667) checked out that exact SHA. Four Ubuntu x86 runners played [seeds 1–4](https://github.com/autonomous-ai/physical-ai/actions/runs/51825760927/job/160223631375) and then [5–120](https://github.com/autonomous-ai/physical-ai/actions/runs/51826126123/job/160237104850). The batches used the same checker. Only the first seed and plays per runner changed. No lamp code changed.

## What failed

**The virtual ring in `pai-sim` drew a steady light for every pulse at level 5.** Seeds 4, 16, 28, 40, 52, 64, 76, 88, 100 and 112 cover all ten colours. In all ten recordings `pai-act` submitted the correct request, `pai-light` selected that request with the correct pattern, and the ring reported the expected colour and level on both topics. Across 1,034 sampled frames the brightest channel stayed at 120 with no bright arc. The 20 pulses below level 5 each had a moving peak in 27–31 distinct positions.

In [the simulator's ring renderer](https://github.com/autonomous-ai/physical-ai/blob/9ae03697d5b579cfa253c3e16a971c87c2af6790/os/crates/sim/src/ring.rs#L439-L470), `top = level / 5`. At level 5, `min(1, 1.35 × top) − top` is zero. Multiplying the pulse by zero gives exactly the same brightness at every position. The [product renderer](https://github.com/autonomous-ai/physical-ai/blob/9ae03697d5b579cfa253c3e16a971c87c2af6790/os/crates/ring-loop/src/ring_face.rs#L105-L115) uses a different glow table with a 0.90 base at level 5. This count covers the virtual lamp only.

**Two separate gaze checks missed the 200 ms scene deadline.** Both light cases passed. The recorded looks arrived in batches. The recordings establish a timing miss in the `pai-attention` check but cannot separate runner scheduling, recorder delay and attention processing time.

| Seed | Look and aim evidence in rec.jsonl |
|---:|---|
| 21 | Look 8297 had its next recorded aim at 8307, stamped 400 ms later. Looks 8297 and 8302 and aims 8307 and 8308 share a receipt time. The aim sequence advances from 117 to 118 without a gap. |
| 42 | The first two looks, 1741 and 1748, share a receipt time. The first recorded aim, 1767, is sequence 2, stamped 600 and 400 ms later respectively. The recording cannot establish when aim 1 occurred. |

## How to read the evidence

[The generator](os/tools/brain-v3-acceptance/made-scene.py) made 120 distinct scenes with a private sample act in each virtual lamp's added-acts folder. The scripted answer asks for the light beside one turn and return. Steady lights cover the full ten colours by five brightness levels. Every colour also has two breaths, two candles and three pulses.

[The check](os/tools/brain-v3-acceptance/check.py) follows the act's cause to `light/request`, matches its ID on `light/show`, and checks the source and light on `light/reached`. Each row gives the requested colour and level. The received colour and level matched those values in **every row**. The drawn column gives a matching `light/drawn` record after the receipt while the voice was speaking and the body move was in progress. The first speaking frame is the first matching drawn sample during speech. The recorder can collect several topics in one tick, so their first sample numbers can be out of publication order. Move is the body's completion record. Yaw is the measured range from `body/joint_states`, in degrees.

The request, show, reached, drawn, speaking and move columns use the recording's own `n` numbers. The Actions artifacts `plays-0` through `plays-3` contain the recordings with `cases.json` identifying each seed. For seeds 1–4 the machine index is seed minus one. For seeds 5–120 it is the integer part of (seed − 5) / 29.

[The viewer sampler](os/tools/brain-v3-acceptance/light-view.py) read all 32 pixels of `ring.json` about every 50 ms. The check used the 5.2 seconds following the ring's first reached stamp, for 12,429 frames total. Max channel gives the range of the brightest RGB component across pixels and time. Peak positions count distinct brightest locations in nonuniform frames. A breath changes uniformly. The two receipts alone do not verify pattern motion.

## Evidence by seed

| Seed | Asked | Pattern | Request | Show | Reached | Drawn while speaking | First speaking frame | Move | Yaw ° | Frames | Max channel | Peak positions | Result |
|---:|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---|
| 1 | yellow 1 | steady | 6535 | 6539 | 6665 | 6840 | 6551 | 8406 | 22.1 | 104 | 24–24 | 0 | ok |
| 2 | blue 2 | breathe 5000 ms | 6136 | 6141 | 6264 | 6431 | 6148 | 8025 | 19.4 | 103 | 24–48 | 0 | ok |
| 3 | orange 3 | candle 2500 ms | 6349 | 6350 | 6477 | 6646 | 6364 | 8236 | 19.9 | 104 | 58–72 | 19 | ok |
| 4 | warm 5 | pulse 3000 ms | 5724 | 5725 | 5851 | 5988 | 5736 | 7302 | 33.0 | 104 | 120–120 | 0 | bad |
| 5 | green 2 | steady | 5937 | 5938 | 6069 | 6231 | 5949 | 7814 | 17.0 | 103 | 48–48 | 0 | ok |
| 6 | purple 4 | breathe 5000 ms | 5566 | 5567 | 5690 | 5868 | 5576 | 7448 | 27.2 | 103 | 24–96 | 0 | ok |
| 7 | white 5 | candle 1500 ms | 5603 | 5604 | 5724 | 5903 | 5608 | 7495 | 15.2 | 104 | 96–120 | 22 | ok |
| 8 | red 2 | pulse 3000 ms | 5826 | 5827 | 5950 | 6091 | 5833 | 7400 | 28.8 | 104 | 48–65 | 30 | ok |
| 9 | cyan 3 | steady | 6465 | 6466 | 6588 | 6771 | 6477 | 8338 | 18.5 | 103 | 72–72 | 0 | ok |
| 10 | pink 4 | steady | 5898 | 5899 | 6026 | 6195 | 5909 | 7790 | 33.4 | 104 | 96–96 | 0 | ok |
| 11 | yellow 5 | steady | 6444 | 6445 | 6566 | 6740 | 6454 | 8340 | 26.0 | 103 | 120–120 | 0 | ok |
| 12 | blue 3 | pulse 3000 ms | 6472 | 6473 | 6591 | 6765 | 6479 | 8361 | 18.4 | 103 | 72–97 | 29 | ok |
| 13 | red 1 | steady | 6525 | 6528 | 6657 | 6830 | 6538 | 8363 | 22.4 | 104 | 24–24 | 0 | ok |
| 14 | cyan 2 | breathe 5000 ms | 6170 | 6171 | 6297 | 6486 | 6190 | 8069 | 29.5 | 104 | 24–48 | 0 | ok |
| 15 | pink 3 | candle 1500 ms | 6186 | 6187 | 6309 | 6477 | 6196 | 8055 | 19.9 | 104 | 58–72 | 23 | ok |
| 16 | yellow 5 | pulse 5000 ms | 6444 | 6445 | 6569 | 6738 | 6454 | 8318 | 18.0 | 103 | 120–120 | 0 | bad |
| 17 | blue 2 | steady | 6190 | 6191 | 6310 | 6475 | 6188 | 8066 | 27.9 | 103 | 48–48 | 0 | ok |
| 18 | orange 4 | breathe 5000 ms | 6456 | 6457 | 6580 | 6749 | 6466 | 8301 | 17.0 | 104 | 24–96 | 0 | ok |
| 19 | warm 5 | candle 1500 ms | 5504 | 5505 | 5629 | 5804 | 5516 | 7386 | 26.0 | 104 | 96–120 | 22 | ok |
| 20 | green 2 | pulse 4000 ms | 5658 | 5659 | 5799 | 5919 | 5667 | 7515 | 33.0 | 103 | 48–65 | 28 | ok |
| 21 | purple 3 | steady | 6361 | 6362 | 6486 | 6656 | 6360 | 8026 | 28.0 | 103 | 72–72 | 0 | ok |
| 22 | white 4 | steady | 5789 | 5790 | 5922 | 6113 | 5801 | 7295 | 19.6 | 103 | 96–96 | 0 | ok |
| 23 | red 5 | steady | 5804 | 5805 | 5921 | 6108 | 5821 | 7639 | 19.7 | 104 | 120–120 | 0 | ok |
| 24 | cyan 4 | pulse 4000 ms | 6427 | 6428 | 6556 | 6729 | 6439 | 8308 | 17.2 | 103 | 96–120 | 30 | ok |
| 25 | green 1 | steady | 6132 | 6133 | 6253 | 6423 | 6139 | 8029 | 19.7 | 104 | 24–24 | 0 | ok |
| 26 | purple 2 | breathe 4500 ms | 6184 | 6185 | 6305 | 6470 | 6192 | 8056 | 14.1 | 104 | 24–48 | 0 | ok |
| 27 | white 3 | candle 2500 ms | 6461 | 6462 | 6581 | 6750 | 6460 | 8350 | 20.7 | 103 | 58–72 | 18 | ok |
| 28 | red 5 | pulse 5000 ms | 5628 | 5629 | 5760 | 5954 | 5641 | 7532 | 16.4 | 104 | 120–120 | 0 | bad |
| 29 | cyan 2 | steady | 5878 | 5879 | 6006 | 6172 | 5885 | 7771 | 27.2 | 104 | 48–48 | 0 | ok |
| 30 | pink 4 | breathe 5000 ms | 6473 | 6474 | 6601 | 6771 | 6481 | 8347 | 27.4 | 103 | 24–96 | 0 | ok |
| 31 | yellow 5 | candle 4000 ms | 6191 | 6192 | 6319 | 6493 | 6203 | 8078 | 25.8 | 103 | 96–120 | 11 | ok |
| 32 | blue 2 | pulse 4000 ms | 5781 | 5785 | 5903 | 6071 | 5789 | 7648 | 28.0 | 104 | 48–65 | 30 | ok |
| 33 | orange 3 | steady | 5584 | 5585 | 5710 | 5887 | 5592 | 7479 | 19.9 | 104 | 72–72 | 0 | ok |
| 34 | warm 4 | steady | 5851 | 5852 | 5971 | 6130 | 5859 | 7722 | 25.8 | 103 | 96–96 | 0 | ok |
| 35 | green 5 | steady | 5748 | 5749 | 5872 | 6038 | 5759 | 7613 | 31.1 | 104 | 120–120 | 0 | ok |
| 36 | purple 3 | pulse 4000 ms | 6161 | 6162 | 6287 | 6461 | 6171 | 7989 | 21.4 | 104 | 72–97 | 30 | ok |
| 37 | blue 1 | steady | 6102 | 6103 | 6234 | 6406 | 6113 | 7938 | 27.1 | 104 | 24–24 | 0 | ok |
| 38 | orange 2 | breathe 4500 ms | 6235 | 6236 | 6337 | 6513 | 6241 | 7984 | 24.3 | 104 | 24–48 | 0 | ok |
| 39 | warm 3 | candle 2500 ms | 6060 | 6061 | 6184 | 6351 | 6068 | 7882 | 27.8 | 104 | 58–72 | 20 | ok |
| 40 | green 5 | pulse 4000 ms | 6018 | 6019 | 6145 | 6315 | 6028 | 7788 | 25.9 | 103 | 120–120 | 0 | bad |
| 41 | purple 2 | steady | 5793 | 5794 | 5907 | 6088 | 5798 | 7656 | 28.4 | 103 | 48–48 | 0 | ok |
| 42 | white 4 | breathe 5000 ms | 5864 | 5865 | 5982 | 6116 | 5862 | 7336 | 30.8 | 104 | 24–96 | 0 | ok |
| 43 | red 5 | candle 1500 ms | 5409 | 5410 | 5516 | 5704 | 5415 | 7116 | 32.2 | 104 | 96–120 | 22 | ok |
| 44 | cyan 2 | pulse 3000 ms | 6095 | 6096 | 6225 | 6407 | 6109 | 7952 | 18.4 | 103 | 48–65 | 28 | ok |
| 45 | pink 3 | steady | 5392 | 5393 | 5491 | 5619 | 5403 | 6897 | 14.4 | 104 | 72–72 | 0 | ok |
| 46 | yellow 4 | steady | 6072 | 6073 | 6198 | 6389 | 6085 | 7862 | 22.3 | 104 | 96–96 | 0 | ok |
| 47 | blue 5 | steady | 5839 | 5840 | 5962 | 6138 | 5848 | 7720 | 26.5 | 104 | 120–120 | 0 | ok |
| 48 | orange 4 | pulse 3000 ms | 6088 | 6089 | 6211 | 6391 | 6096 | 7963 | 27.7 | 103 | 96–120 | 29 | ok |
| 49 | cyan 1 | steady | 5489 | 5490 | 5612 | 5733 | 5495 | 7057 | 21.9 | 103 | 24–24 | 0 | ok |
| 50 | pink 2 | breathe 4500 ms | 5895 | 5896 | 6007 | 6170 | 5901 | 7757 | 30.1 | 104 | 24–48 | 0 | ok |
| 51 | yellow 3 | candle 1000 ms | 5414 | 5415 | 5508 | 5689 | 5413 | 7195 | 19.1 | 104 | 58–72 | 27 | ok |
| 52 | blue 5 | pulse 3000 ms | 5532 | 5533 | 5656 | 5829 | 5540 | 7411 | 20.7 | 103 | 120–120 | 0 | bad |
| 53 | orange 2 | steady | 5859 | 5860 | 5981 | 6101 | 5872 | 7259 | 19.8 | 104 | 48–48 | 0 | ok |
| 54 | warm 4 | breathe 4500 ms | 5741 | 5742 | 5861 | 5989 | 5748 | 7196 | 22.0 | 103 | 24–96 | 0 | ok |
| 55 | green 5 | candle 1000 ms | 5705 | 5706 | 5811 | 5982 | 5712 | 7385 | 21.1 | 104 | 96–120 | 25 | ok |
| 56 | purple 2 | pulse 3000 ms | 5096 | 5097 | 5201 | 5364 | 5103 | 6727 | 25.7 | 104 | 48–65 | 27 | ok |
| 57 | white 3 | steady | 5365 | 5366 | 5482 | 5662 | 5372 | 7180 | 27.5 | 104 | 72–72 | 0 | ok |
| 58 | red 4 | steady | 6332 | 6333 | 6488 | 6640 | 6395 | 8049 | 26.4 | 104 | 96–96 | 0 | ok |
| 59 | cyan 5 | steady | 6413 | 6414 | 6536 | 6703 | 6421 | 8253 | 16.7 | 104 | 120–120 | 0 | ok |
| 60 | pink 3 | pulse 4000 ms | 5758 | 5759 | 5884 | 6035 | 5766 | 7563 | 27.4 | 103 | 72–97 | 30 | ok |
| 61 | purple 1 | steady | 5561 | 5562 | 5689 | 5863 | 5571 | 7327 | 27.6 | 104 | 24–24 | 0 | ok |
| 62 | white 2 | breathe 4500 ms | 5887 | 5889 | 6037 | 6139 | 5893 | 7391 | 27.6 | 104 | 24–48 | 0 | ok |
| 63 | red 3 | candle 4000 ms | 5791 | 5792 | 5914 | 6097 | 5806 | 7663 | 23.6 | 104 | 58–72 | 12 | ok |
| 64 | cyan 5 | pulse 4000 ms | 5867 | 5868 | 5993 | 6122 | 5880 | 7698 | 22.9 | 104 | 120–120 | 0 | bad |
| 65 | pink 2 | steady | 6353 | 6354 | 6478 | 6650 | 6365 | 8238 | 20.5 | 103 | 48–48 | 0 | ok |
| 66 | yellow 4 | breathe 4500 ms | 5813 | 5814 | 5939 | 6110 | 5821 | 7703 | 27.5 | 103 | 24–96 | 0 | ok |
| 67 | blue 5 | candle 4000 ms | 6450 | 6451 | 6584 | 6754 | 6459 | 8296 | 22.1 | 103 | 96–120 | 11 | ok |
| 68 | orange 2 | pulse 4000 ms | 6187 | 6188 | 6310 | 6480 | 6198 | 8073 | 20.5 | 103 | 48–65 | 30 | ok |
| 69 | warm 3 | steady | 5884 | 5885 | 6005 | 6175 | 5891 | 7765 | 27.2 | 104 | 72–72 | 0 | ok |
| 70 | green 4 | steady | 6171 | 6172 | 6293 | 6461 | 6178 | 8071 | 26.7 | 103 | 96–96 | 0 | ok |
| 71 | purple 5 | steady | 5497 | 5498 | 5628 | 5804 | 5512 | 7390 | 16.4 | 104 | 120–120 | 0 | ok |
| 72 | white 4 | pulse 5000 ms | 6393 | 6394 | 6523 | 6691 | 6403 | 8285 | 24.3 | 103 | 96–120 | 31 | ok |
| 73 | orange 1 | steady | 6418 | 6419 | 6542 | 6722 | 6429 | 8298 | 27.1 | 103 | 24–24 | 0 | ok |
| 74 | warm 2 | breathe 5000 ms | 6414 | 6415 | 6539 | 6711 | 6427 | 8300 | 19.6 | 104 | 24–48 | 0 | ok |
| 75 | green 3 | candle 1000 ms | 5632 | 5633 | 5761 | 5930 | 5638 | 7528 | 23.8 | 104 | 58–72 | 31 | ok |
| 76 | purple 5 | pulse 5000 ms | 6396 | 6397 | 6515 | 6686 | 6395 | 8287 | 21.2 | 103 | 120–120 | 0 | bad |
| 77 | white 2 | steady | 5889 | 5890 | 6008 | 6174 | 5899 | 7756 | 21.4 | 103 | 48–48 | 0 | ok |
| 78 | red 4 | breathe 5000 ms | 5901 | 5902 | 6025 | 6218 | 5912 | 7783 | 23.4 | 104 | 24–96 | 0 | ok |
| 79 | cyan 5 | candle 1000 ms | 5902 | 5907 | 6024 | 6193 | 5906 | 7792 | 27.4 | 104 | 96–120 | 30 | ok |
| 80 | pink 2 | pulse 4000 ms | 5866 | 5867 | 5989 | 6154 | 5873 | 7749 | 29.3 | 104 | 48–65 | 30 | ok |
| 81 | yellow 3 | steady | 6188 | 6189 | 6306 | 6477 | 6194 | 8070 | 20.2 | 104 | 72–72 | 0 | ok |
| 82 | blue 4 | steady | 6466 | 6467 | 6600 | 6770 | 6481 | 8356 | 17.9 | 103 | 96–96 | 0 | ok |
| 83 | orange 5 | steady | 6193 | 6194 | 6319 | 6490 | 6207 | 8075 | 24.3 | 104 | 120–120 | 0 | ok |
| 84 | warm 3 | pulse 4000 ms | 6197 | 6198 | 6319 | 6497 | 6204 | 8091 | 26.6 | 103 | 72–97 | 30 | ok |
| 85 | pink 1 | steady | 5905 | 5906 | 6029 | 6196 | 5915 | 7786 | 20.7 | 104 | 24–24 | 0 | ok |
| 86 | yellow 2 | breathe 4500 ms | 6174 | 6175 | 6295 | 6465 | 6182 | 8054 | 27.3 | 103 | 24–48 | 0 | ok |
| 87 | blue 3 | candle 2500 ms | 5600 | 5601 | 5720 | 5898 | 5605 | 7487 | 25.7 | 103 | 58–72 | 18 | ok |
| 88 | orange 5 | pulse 4000 ms | 6460 | 6461 | 6585 | 6755 | 6472 | 8345 | 14.9 | 104 | 120–120 | 0 | bad |
| 89 | warm 2 | steady | 5843 | 5844 | 5967 | 6138 | 5854 | 7673 | 23.2 | 103 | 48–48 | 0 | ok |
| 90 | green 4 | breathe 4000 ms | 5594 | 5595 | 5713 | 5890 | 5602 | 7478 | 32.8 | 103 | 24–96 | 0 | ok |
| 91 | purple 5 | candle 2500 ms | 5473 | 5474 | 5601 | 5777 | 5484 | 7366 | 32.5 | 104 | 96–120 | 18 | ok |
| 92 | white 2 | pulse 5000 ms | 5791 | 5792 | 5918 | 6075 | 5801 | 7381 | 16.3 | 104 | 48–65 | 31 | ok |
| 93 | red 3 | steady | 6204 | 6205 | 6325 | 6495 | 6214 | 8098 | 23.8 | 104 | 72–72 | 0 | ok |
| 94 | cyan 4 | steady | 5878 | 5879 | 6001 | 6177 | 5884 | 7709 | 22.6 | 104 | 96–96 | 0 | ok |
| 95 | pink 5 | steady | 5896 | 5897 | 6016 | 6181 | 5906 | 7773 | 26.1 | 104 | 120–120 | 0 | ok |
| 96 | yellow 4 | pulse 5000 ms | 6394 | 6395 | 6510 | 6677 | 6408 | 8136 | 22.0 | 103 | 96–120 | 30 | ok |
| 97 | white 1 | steady | 5543 | 5544 | 5667 | 5846 | 5553 | 7387 | 27.1 | 104 | 24–24 | 0 | ok |
| 98 | red 2 | breathe 4500 ms | 6435 | 6436 | 6558 | 6734 | 6448 | 8330 | 27.3 | 104 | 24–48 | 0 | ok |
| 99 | cyan 3 | candle 2500 ms | 5600 | 5601 | 5734 | 5903 | 5612 | 7467 | 19.4 | 103 | 58–72 | 17 | ok |
| 100 | pink 5 | pulse 4000 ms | 5956 | 5957 | 6080 | 6249 | 5965 | 7727 | 31.4 | 103 | 120–120 | 0 | bad |
| 101 | yellow 2 | steady | 6421 | 6424 | 6542 | 6717 | 6423 | 8294 | 25.4 | 103 | 48–48 | 0 | ok |
| 102 | blue 4 | breathe 5000 ms | 5541 | 5545 | 5673 | 5840 | 5553 | 7433 | 17.9 | 104 | 24–96 | 0 | ok |
| 103 | orange 5 | candle 1000 ms | 5884 | 5885 | 6004 | 6184 | 5891 | 7765 | 28.6 | 104 | 96–120 | 28 | ok |
| 104 | warm 2 | pulse 5000 ms | 6193 | 6194 | 6315 | 6492 | 6202 | 8079 | 20.0 | 104 | 48–65 | 31 | ok |
| 105 | green 3 | steady | 5590 | 5591 | 5712 | 5890 | 5600 | 7486 | 23.8 | 103 | 72–72 | 0 | ok |
| 106 | purple 4 | steady | 5490 | 5491 | 5602 | 5750 | 5497 | 7317 | 29.5 | 104 | 96–96 | 0 | ok |
| 107 | white 5 | steady | 5503 | 5504 | 5630 | 5816 | 5509 | 7352 | 24.9 | 104 | 120–120 | 0 | ok |
| 108 | red 3 | pulse 3000 ms | 6074 | 6075 | 6171 | 6331 | 6086 | 7914 | 27.7 | 104 | 72–97 | 28 | ok |
| 109 | warm 1 | steady | 5658 | 5659 | 5788 | 5954 | 5666 | 7555 | 24.6 | 104 | 24–24 | 0 | ok |
| 110 | green 2 | breathe 4000 ms | 6058 | 6059 | 6181 | 6351 | 6067 | 7944 | 22.7 | 103 | 24–48 | 0 | ok |
| 111 | purple 3 | candle 4000 ms | 5429 | 5430 | 5555 | 5714 | 5438 | 7236 | 29.7 | 104 | 58–72 | 12 | ok |
| 112 | white 5 | pulse 5000 ms | 5903 | 5904 | 6026 | 6213 | 5912 | 7635 | 29.0 | 103 | 120–120 | 0 | bad |
| 113 | red 2 | steady | 6149 | 6150 | 6275 | 6430 | 6160 | 7952 | 19.5 | 104 | 48–48 | 0 | ok |
| 114 | cyan 4 | breathe 5000 ms | 6167 | 6168 | 6244 | 6438 | 6172 | 7987 | 30.4 | 103 | 24–96 | 0 | ok |
| 115 | pink 5 | candle 2500 ms | 5922 | 5923 | 6045 | 6215 | 5930 | 7821 | 26.3 | 104 | 96–120 | 17 | ok |
| 116 | yellow 2 | pulse 5000 ms | 6195 | 6196 | 6318 | 6484 | 6202 | 8072 | 21.3 | 103 | 48–65 | 31 | ok |
| 117 | blue 3 | steady | 6122 | 6123 | 6245 | 6419 | 6131 | 8015 | 26.0 | 104 | 72–72 | 0 | ok |
| 118 | orange 4 | steady | 5629 | 5630 | 5749 | 5934 | 5638 | 7517 | 20.3 | 103 | 96–96 | 0 | ok |
| 119 | warm 5 | steady | 6368 | 6369 | 6493 | 6674 | 6377 | 8269 | 20.2 | 103 | 120–120 | 0 | ok |
| 120 | green 4 | pulse 4000 ms | 6473 | 6474 | 6600 | 6778 | 6486 | 8321 | 26.1 | 103 | 96–120 | 30 | ok |
