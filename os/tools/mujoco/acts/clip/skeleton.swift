// The skeletons in a folder of pictures, one JSON line for each picture, in their order. Apple's Vision reads them:
// people, cats and dogs. Nothing to install on a Mac; clip.py builds and calls it.
//
//   swiftc -O skeleton.swift -o skeleton
//   ./skeleton PICTURES [person|animal|both] [DRAWN] > points.jsonl
//
// A line: {"picture": "00012.jpg", "wide": 1.78, "bodies": [{"kind": "person", "points": {"nose": [x, y, sure], ...}}]}
// x and y are in picture heights, from the left and from the bottom. DRAWN gets each picture with its skeleton on it.
import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers
import Vision

let arguments = CommandLine.arguments
guard arguments.count > 1 else {
    FileHandle.standardError.write(Data("skeleton PICTURES [person|animal|both] [DRAWN]\n".utf8))
    exit(2)
}
let folder = URL(fileURLWithPath: arguments[1], isDirectory: true)
let who = arguments.count > 2 ? arguments[2] : "both"
let drawn = arguments.count > 3 ? URL(fileURLWithPath: arguments[3], isDirectory: true) : nil

let person: [(String, VNHumanBodyPoseObservation.JointName)] = [
    ("nose", .nose), ("neck", .neck), ("hips", .root),
    ("left_eye", .leftEye), ("right_eye", .rightEye), ("left_ear", .leftEar), ("right_ear", .rightEar),
    ("left_shoulder", .leftShoulder), ("right_shoulder", .rightShoulder),
    ("left_elbow", .leftElbow), ("right_elbow", .rightElbow), ("left_hand", .leftWrist), ("right_hand", .rightWrist),
    ("left_hip", .leftHip), ("right_hip", .rightHip), ("left_knee", .leftKnee), ("right_knee", .rightKnee),
    ("left_foot", .leftAnkle), ("right_foot", .rightAnkle),
]
let animal: [(String, VNAnimalBodyPoseObservation.JointName)] = [
    ("nose", .nose), ("neck", .neck), ("hips", .tailTop), ("tail", .tailBottom), ("tail_middle", .tailMiddle),
    ("left_eye", .leftEye), ("right_eye", .rightEye), ("left_ear", .leftEarTop), ("right_ear", .rightEarTop),
    ("left_shoulder", .leftFrontElbow), ("right_shoulder", .rightFrontElbow),
    ("left_knee", .leftFrontKnee), ("right_knee", .rightFrontKnee),
    ("left_foot", .leftFrontPaw), ("right_foot", .rightFrontPaw),
    ("left_back_elbow", .leftBackElbow), ("right_back_elbow", .rightBackElbow),
    ("left_back_knee", .leftBackKnee), ("right_back_knee", .rightBackKnee),
    ("left_back_foot", .leftBackPaw), ("right_back_foot", .rightBackPaw),
]
let bones: [String: [(String, String)]] = [
    "person": [
        ("nose", "neck"), ("left_ear", "left_eye"), ("left_eye", "nose"), ("right_ear", "right_eye"), ("right_eye", "nose"),
        ("neck", "left_shoulder"), ("neck", "right_shoulder"), ("left_shoulder", "left_elbow"), ("left_elbow", "left_hand"),
        ("right_shoulder", "right_elbow"), ("right_elbow", "right_hand"), ("neck", "hips"), ("hips", "left_hip"),
        ("hips", "right_hip"), ("left_hip", "left_knee"), ("left_knee", "left_foot"), ("right_hip", "right_knee"),
        ("right_knee", "right_foot"),
    ],
    "animal": [
        ("nose", "neck"), ("left_ear", "left_eye"), ("left_eye", "nose"), ("right_ear", "right_eye"), ("right_eye", "nose"),
        ("neck", "hips"), ("hips", "tail_middle"), ("tail_middle", "tail"), ("neck", "left_shoulder"),
        ("neck", "right_shoulder"), ("left_shoulder", "left_knee"), ("left_knee", "left_foot"),
        ("right_shoulder", "right_knee"), ("right_knee", "right_foot"), ("hips", "left_back_elbow"),
        ("hips", "right_back_elbow"), ("left_back_elbow", "left_back_knee"), ("left_back_knee", "left_back_foot"),
        ("right_back_elbow", "right_back_knee"), ("right_back_knee", "right_back_foot"),
    ],
]
let least: Float = 0.15  // a point under this is a guess

typealias Body = (kind: String, points: [String: [Double]])

func place(_ point: VNRecognizedPoint, _ wide: Double) -> [Double]? {
    guard point.confidence >= least else { return nil }
    return [Double(point.location.x) * wide, Double(point.location.y), Double(point.confidence)].map {
        ($0 * 10_000).rounded() / 10_000
    }
}

func read(_ image: CGImage) -> [Body] {
    let wide = Double(image.width) / Double(image.height)
    let people = VNDetectHumanBodyPoseRequest(), animals = VNDetectAnimalBodyPoseRequest()
    let asked: [VNRequest] = who == "person" ? [people] : who == "animal" ? [animals] : [people, animals]
    do { try VNImageRequestHandler(cgImage: image).perform(asked) } catch {
        FileHandle.standardError.write(Data("a picture could not be read: \(error.localizedDescription)\n".utf8))
        return []
    }
    var found: [Body] = []
    for one in people.results ?? [] {
        guard let all = try? one.recognizedPoints(.all) else { continue }
        let points = person.compactMap { name, joint in all[joint].flatMap { place($0, wide) }.map { (name, $0) } }
        found.append(("person", Dictionary(uniqueKeysWithValues: points)))
    }
    for one in animals.results ?? [] {
        guard let all = try? one.recognizedPoints(.all) else { continue }
        let points = animal.compactMap { name, joint in all[joint].flatMap { place($0, wide) }.map { (name, $0) } }
        found.append(("animal", Dictionary(uniqueKeysWithValues: points)))
    }
    return found.filter { $0.points.count >= 4 }
}

func draw(_ image: CGImage, _ bodies: [Body], _ file: URL) {
    let high = Double(image.height)
    guard let canvas = CGContext(
        data: nil, width: image.width, height: image.height, bitsPerComponent: 8, bytesPerRow: 0,
        space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue
    ) else { return }
    canvas.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
    canvas.setLineCap(.round)
    canvas.setLineWidth(max(2, high / 110))
    for body in bodies {
        let at = body.points.mapValues { CGPoint(x: $0[0] * high, y: $0[1] * high) }
        canvas.setStrokeColor(CGColor(red: 1, green: 0.62, blue: 0.1, alpha: 0.95))
        for (a, b) in bones[body.kind] ?? [] {
            guard let from = at[a], let to = at[b] else { continue }
            canvas.move(to: from)
            canvas.addLine(to: to)
            canvas.strokePath()
        }
        canvas.setFillColor(CGColor(red: 1, green: 1, blue: 1, alpha: 0.95))
        let r = max(2, high / 130)
        for point in at.values { canvas.fillEllipse(in: CGRect(x: point.x - r, y: point.y - r, width: 2 * r, height: 2 * r)) }
    }
    guard let made = canvas.makeImage(),
          let to = CGImageDestinationCreateWithURL(file as CFURL, UTType.jpeg.identifier as CFString, 1, nil)
    else { return }
    CGImageDestinationAddImage(to, made, [kCGImageDestinationLossyCompressionQuality: 0.85] as CFDictionary)
    CGImageDestinationFinalize(to)
}

let pictures = ((try? FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil)) ?? [])
    .filter { $0.pathExtension == "jpg" }
    .sorted { $0.lastPathComponent < $1.lastPathComponent }
var lines = [String?](repeating: nil, count: pictures.count)
let lock = NSLock()
DispatchQueue.concurrentPerform(iterations: pictures.count) { i in
    autoreleasepool {
        guard let source = CGImageSourceCreateWithURL(pictures[i] as CFURL, nil),
              let image = CGImageSourceCreateImageAtIndex(source, 0, nil)
        else { return }
        let bodies = read(image)
        if let drawn { draw(image, bodies, drawn.appendingPathComponent(pictures[i].lastPathComponent)) }
        let line: [String: Any] = [
            "picture": pictures[i].lastPathComponent,
            "wide": Double(image.width) / Double(image.height),
            "bodies": bodies.map { ["kind": $0.kind, "points": $0.points] as [String: Any] },
        ]
        if let data = try? JSONSerialization.data(withJSONObject: line, options: [.sortedKeys]) {
            lock.lock()
            lines[i] = String(decoding: data, as: UTF8.self)
            lock.unlock()
        }
    }
}
for line in lines { if let line { print(line) } }
