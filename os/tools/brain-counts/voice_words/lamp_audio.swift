// Read one local WAV from stdin. Never hand a file name or any text to a player.
import AVFoundation
import Foundation

final class Playback: NSObject, AVAudioPlayerDelegate {
    func audioPlayerDidFinishPlaying(_ player: AVAudioPlayer, successfully flag: Bool) {
        exit(flag ? 0 : 1)
    }

    func audioPlayerDecodeErrorDidOccur(_ player: AVAudioPlayer, error: Error?) {
        exit(1)
    }
}

let wav = FileHandle.standardInput.readDataToEndOfFile()
guard let player = try? AVAudioPlayer(data: wav) else { exit(1) }
if CommandLine.arguments.dropFirst().first == "--decode-only" { exit(0) }
let playback = Playback()
player.delegate = playback
guard player.play() else { exit(1) }
RunLoop.main.run()
exit(1)
