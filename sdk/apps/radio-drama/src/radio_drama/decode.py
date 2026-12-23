"""An episode's sound, decoded on the lamp with the FFmpeg libraries its image already holds (libavformat 59,
libavcodec 59, libavutil 57, libswresample 4 on Debian 12), through `ctypes`: no program, no package, no `ffmpeg`
command. `pcm_chunks(url)` opens the play link over HTTPS, decodes its sound (the episodes are MP3; any format
libavformat knows, AAC in m4a too) and yields mono S16LE at `RATE`.

Few struct fields are read, each one FFmpeg has kept in place for years: `AVFormatContext.streams` and `nb_streams`,
`AVPacket.stream_index`, `AVFrame.extended_data` and `nb_samples`, `AVCodec.id`. The stream's `codecpar` is found
at its offset for the library's major version (`AVStream` changes shape between FFmpeg versions) and checked by
its own first two fields (the audio type and the decoder's codec id) before it is used."""

import ctypes
from typing import Iterator

RATE = 24_000
LIBS = {
    "avutil": ("libavutil.so.57", "libavutil.so"),
    "swresample": ("libswresample.so.4", "libswresample.so"),
    "avcodec": ("libavcodec.so.59", "libavcodec.so"),
    "avformat": ("libavformat.so.59", "libavformat.so"),
}
AVMEDIA_TYPE_AUDIO = 1
AV_SAMPLE_FMT_S16 = 1
EAGAIN = -11
AVERROR_EOF = -541478725  # FFERRTAG('E','O','F',' ')
# Struct offsets (64-bit), unchanged from FFmpeg 4 to 6.
FMT_NB_STREAMS, FMT_STREAMS = 44, 48
PKT_STREAM_INDEX = 36
FRAME_EXTENDED_DATA, FRAME_NB_SAMPLES, FRAME_FORMAT = 96, 112, 116
CODEC_ID = 20
# `AVStream.codecpar` by libavformat major: 59 is FFmpeg 5.1 (offsetof read from the lamp's own headers, e82d,
# 23 Dec); FFmpeg 6 moved it near the top, after `av_class`, `index` and `id`.
STREAM_CODECPAR = {59: 208, 60: 16, 61: 16, 62: 16}


class DecodeError(Exception):
    pass


def _load(name: str) -> ctypes.CDLL:
    for so in LIBS[name]:
        try:
            return ctypes.CDLL(so)
        except OSError:
            continue
    raise DecodeError(f"lib{name} is not on this lamp")


class _Av:
    """The FFmpeg calls used, with their C types."""

    def __init__(self) -> None:
        P, I, I64, S = ctypes.c_void_p, ctypes.c_int, ctypes.c_int64, ctypes.c_char_p
        PP = ctypes.POINTER(ctypes.c_void_p)
        u, sw, c, f = (_load(n) for n in ("avutil", "swresample", "avcodec", "avformat"))

        def fn(lib, name, res, *args):
            call = getattr(lib, name)
            call.restype, call.argtypes = res, list(args)
            setattr(self, name, call)

        fn(u, "av_dict_set", I, PP, S, S, I)
        fn(u, "av_dict_free", None, PP)
        fn(u, "av_frame_alloc", P)
        fn(u, "av_frame_free", None, PP)
        fn(u, "av_opt_set_int", I, P, S, I64, I)
        fn(u, "av_opt_get_int", I, P, S, I, ctypes.POINTER(ctypes.c_int64))
        fn(f, "avformat_version", ctypes.c_uint)
        fn(f, "avformat_network_init", I)
        fn(f, "avformat_open_input", I, PP, S, P, PP)
        fn(f, "avformat_find_stream_info", I, P, P)
        fn(f, "av_find_best_stream", I, P, I, I, I, PP, I)
        fn(f, "av_read_frame", I, P, P)
        fn(f, "avformat_close_input", None, PP)
        fn(c, "avcodec_alloc_context3", P, P)
        fn(c, "avcodec_parameters_to_context", I, P, P)
        fn(c, "avcodec_open2", I, P, P, P)
        fn(c, "avcodec_send_packet", I, P, P)
        fn(c, "avcodec_receive_frame", I, P, P)
        fn(c, "avcodec_free_context", None, PP)
        fn(c, "av_packet_alloc", P)
        fn(c, "av_packet_unref", None, P)
        fn(c, "av_packet_free", None, PP)
        fn(sw, "swr_alloc", P)
        fn(sw, "swr_init", I, P)
        fn(sw, "swr_convert", I, P, PP, I, P, I)
        fn(sw, "swr_free", None, PP)


_AV: _Av | None = None


def _av() -> _Av:
    global _AV
    if _AV is None:
        _AV = _Av()
        _AV.avformat_network_init()
    return _AV


def _int_at(address: int, offset: int) -> int:
    return ctypes.c_int.from_address(address + offset).value


def _ptr_at(address: int, offset: int) -> int:
    return ctypes.c_void_p.from_address(address + offset).value or 0


def _codecpar(av: "_Av", stream: int, codec_id: int) -> int:
    """The stream's AVCodecParameters, at `AVStream.codecpar` for this libavformat's major version, checked by its own
    first two fields (the audio type and `codec_id`) before it is used."""
    offset = STREAM_CODECPAR.get(av.avformat_version() >> 16)
    if offset is None:
        raise DecodeError(f"libavformat {av.avformat_version() >> 16} is not one this app knows")
    p = _ptr_at(stream, offset)
    if not p or _int_at(p, 0) != AVMEDIA_TYPE_AUDIO or _int_at(p, 4) != codec_id:
        raise DecodeError("the stream's codec parameters are not where this libavformat keeps them")
    return p


def _opt_int(av: _Av, obj: int, name: bytes) -> int:
    out = ctypes.c_int64()
    if av.av_opt_get_int(obj, name, 0, ctypes.byref(out)) < 0:
        raise DecodeError(f"the decoder has no {name.decode()}")
    return out.value


def pcm_chunks(url: str, rate: int = RATE, timeout_s: int = 15) -> Iterator[bytes]:
    """Decode `url` (an episode's play link) to mono S16LE at `rate`, one decoded frame's worth at a time. Blocking:
    run it in a thread. Raises DecodeError when the link can't be opened or holds no sound it can decode."""
    av = _av()
    fmt = ctypes.c_void_p()
    opts = ctypes.c_void_p()
    ctx = ctypes.c_void_p()
    pkt = ctypes.c_void_p(av.av_packet_alloc())
    frame = ctypes.c_void_p(av.av_frame_alloc())
    swr = ctypes.c_void_p()
    try:
        av.av_dict_set(ctypes.byref(opts), b"rw_timeout", str(timeout_s * 1_000_000).encode(), 0)
        av.av_dict_set(ctypes.byref(opts), b"reconnect", b"1", 0)
        if av.avformat_open_input(ctypes.byref(fmt), url.encode(), None, ctypes.byref(opts)) < 0:
            raise DecodeError("the play link could not be opened")
        if av.avformat_find_stream_info(fmt, None) < 0:
            raise DecodeError("the play link's streams could not be read")
        codec = ctypes.c_void_p()
        index = av.av_find_best_stream(fmt, AVMEDIA_TYPE_AUDIO, -1, -1, ctypes.byref(codec), 0)
        if index < 0 or not codec.value:
            raise DecodeError("the play link holds no sound this lamp can decode")
        if index >= _int_at(fmt.value, FMT_NB_STREAMS):
            raise DecodeError("the sound's stream is out of range")
        stream = _ptr_at(_ptr_at(fmt.value, FMT_STREAMS), 8 * index)
        par = _codecpar(av, stream, _int_at(codec.value, CODEC_ID))
        ctx.value = av.avcodec_alloc_context3(codec)
        if not ctx.value or av.avcodec_parameters_to_context(ctx, par) < 0 or av.avcodec_open2(ctx, codec, None) < 0:
            raise DecodeError("the decoder could not be opened")
        in_rate, channels = _opt_int(av, ctx.value, b"ar"), _opt_int(av, ctx.value, b"ac")

        def start_resampler() -> None:
            # The decoder's sample format is known for sure only once it has made a frame (MP3 and AAC decode to planar
            # float), so the resampler starts at the first one.
            swr.value = av.swr_alloc()
            for name, value in (
                (b"in_channel_count", channels), (b"in_sample_rate", in_rate),
                (b"in_sample_fmt", _int_at(frame.value, FRAME_FORMAT)),
                (b"out_channel_count", 1), (b"out_sample_rate", rate), (b"out_sample_fmt", AV_SAMPLE_FMT_S16),
            ):
                if av.av_opt_set_int(swr, name, value, 0) < 0:
                    raise DecodeError(f"the resampler takes no {name.decode()}")
            if av.swr_init(swr) < 0:
                raise DecodeError("the resampler could not start")

        def frames() -> Iterator[bytes]:
            while True:
                got = av.avcodec_receive_frame(ctx, frame)
                if got in (EAGAIN, AVERROR_EOF):
                    return
                if got < 0:
                    raise DecodeError("a frame could not be decoded")
                if not swr.value:
                    start_resampler()
                samples = _int_at(frame.value, FRAME_NB_SAMPLES)
                most = samples * rate // max(in_rate, 1) + 256
                out = (ctypes.c_uint8 * (most * 2))()
                planes = (ctypes.c_void_p * 1)(ctypes.addressof(out))
                made = av.swr_convert(swr, planes, most, _ptr_at(frame.value, FRAME_EXTENDED_DATA), samples)
                if made < 0:
                    raise DecodeError("the sound could not be resampled")
                if made:
                    yield bytes(out)[: made * 2]

        while av.av_read_frame(fmt, pkt) >= 0:
            try:
                if _int_at(pkt.value, PKT_STREAM_INDEX) == index and av.avcodec_send_packet(ctx, pkt) >= 0:
                    yield from frames()
            finally:
                av.av_packet_unref(pkt)
        av.avcodec_send_packet(ctx, None)  # drain the decoder
        yield from frames()
    finally:
        av.av_dict_free(ctypes.byref(opts))
        if swr.value:
            av.swr_free(ctypes.byref(swr))
        if ctx.value:
            av.avcodec_free_context(ctypes.byref(ctx))
        if fmt.value:
            av.avformat_close_input(ctypes.byref(fmt))
        av.av_frame_free(ctypes.byref(frame))
        av.av_packet_free(ctypes.byref(pkt))
