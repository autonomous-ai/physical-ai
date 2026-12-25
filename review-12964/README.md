# All 16 environments before and after the wording change

The left column shows [main](https://github.com/autonomous-ai/physical-ai/commit/6db92402014eda5c0d35b8a047b1baf1cab3188d). The right shows the [wording change](https://github.com/autonomous-ai/physical-ai/commit/8fff49defd9f9d08615e3e767f8ccdbef18b3fa4). Each caption gives the tab title Chromium reported above the unaltered screenshot. Select a picture to see it at full size.

I used separate SDK installs and virtual lamps on the same Mac. For each ID returned by `pai env ls --all`, I ran `pai env open ID --robot env-copy-check --no-open` and opened the printed loopback URL. I waited for the canvas to report that ID and for the loading screen to disappear before capturing the room. The people and camera can move between captures.

Both catalogs and the starter files matched byte for byte. The only guide difference was the sample time and near-zero joint velocity and effort read from the running simulator in `home-gym/TOPICS.md`. Each side rendered 16 rooms with no browser page errors. The two default rooms and 14 additional rooms kept their IDs.

| Before · 6db9240201 | After · 8fff49defd |
| --- | --- |
| ![bedside-table Before](bedside-table-before.svg) | ![bedside-table After](bedside-table-after.svg) |
| ![comedy-club Before](comedy-club-before.svg) | ![comedy-club After](comedy-club-after.svg) |
| ![dj-club Before](dj-club-before.svg) | ![dj-club After](dj-club-after.svg) |
| ![home-gym Before](home-gym-before.svg) | ![home-gym After](home-gym-after.svg) |
| ![home-office-night Before](home-office-night-before.svg) | ![home-office-night After](home-office-night-after.svg) |
| ![hotel-front-desk Before](hotel-front-desk-before.svg) | ![hotel-front-desk After](hotel-front-desk-after.svg) |
| ![house-party Before](house-party-before.svg) | ![house-party After](house-party-after.svg) |
| ![kitchen-counter Before](kitchen-counter-before.svg) | ![kitchen-counter After](kitchen-counter-after.svg) |
| ![living-room Before](living-room-before.svg) | ![living-room After](living-room-after.svg) |
| ![meeting-room Before](meeting-room-before.svg) | ![meeting-room After](meeting-room-after.svg) |
| ![museum-exhibit Before](museum-exhibit-before.svg) | ![museum-exhibit After](museum-exhibit-after.svg) |
| ![office-reception Before](office-reception-before.svg) | ![office-reception After](office-reception-after.svg) |
| ![photo-booth Before](photo-booth-before.svg) | ![photo-booth After](photo-booth-after.svg) |
| ![poker-night Before](poker-night-before.svg) | ![poker-night After](poker-night-after.svg) |
| ![repair-shop Before](repair-shop-before.svg) | ![repair-shop After](repair-shop-after.svg) |
| ![vet-reception Before](vet-reception-before.svg) | ![vet-reception After](vet-reception-after.svg) |
