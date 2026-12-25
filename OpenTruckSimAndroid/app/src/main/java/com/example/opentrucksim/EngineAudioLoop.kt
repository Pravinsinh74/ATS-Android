package com.example.opentrucksim

import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioTrack
import android.media.MediaCodec
import android.media.MediaExtractor
import android.media.MediaFormat
import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.sin

/**
 * Decodes an ATS 1.32 legacy `.ogg` engine loop once into a silence-trimmed, crossfaded
 * 16-bit PCM buffer and loops it gaplessly via `AudioTrack` (`MODE_STATIC`) with smooth
 * playback-rate RPM pitch scaling. Degrades silently on any codec or device error.
 */
class EngineAudioLoop(private val oggPath: String) {
    private var track: AudioTrack? = null
    private var baseSampleRate: Int = 44100
    private var smoothedPitch: Float = 1.0f
    private var lastUpdateMs: Long = 0L

    @Volatile private var stopped: Boolean = false

    fun start(muted: Boolean) {
        Thread({
            try {
                val decoded = decodeOggToPcm(oggPath) ?: return@Thread
                if (stopped) return@Thread
                val (rawPcm, sampleRate, channels) = decoded
                val seamless = makeSeamlessLoop(rawPcm, sampleRate, channels)
                if (seamless.isEmpty() || stopped) return@Thread

                baseSampleRate = sampleRate
                val chanMask = if (channels >= 2) {
                    AudioFormat.CHANNEL_OUT_STEREO
                } else {
                    AudioFormat.CHANNEL_OUT_MONO
                }
                val bytesPerFrame = channels * 2
                val frameCount = seamless.size / bytesPerFrame
                if (frameCount <= 0) return@Thread

                val audioTrack = AudioTrack.Builder()
                    .setAudioAttributes(
                        AudioAttributes.Builder()
                            .setUsage(AudioAttributes.USAGE_GAME)
                            .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                            .build()
                    )
                    .setAudioFormat(
                        AudioFormat.Builder()
                            .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                            .setSampleRate(sampleRate)
                            .setChannelMask(chanMask)
                            .build()
                    )
                    .setTransferMode(AudioTrack.MODE_STATIC)
                    .setBufferSizeInBytes(seamless.size)
                    .build()

                audioTrack.write(seamless, 0, seamless.size)
                audioTrack.setLoopPoints(0, frameCount, -1)
                audioTrack.setVolume(if (muted) 0f else 0.28f)
                audioTrack.play()
                track = audioTrack
            } catch (_: Throwable) {
                track = null
            }
        }, "ots-engine-audio").start()
    }

    fun update(rpm: Float, throttle: Float, muted: Boolean, volumeScale: Float = 1.0f) {
        val t = track ?: return
        val now = System.currentTimeMillis()
        if (now - lastUpdateMs < 40L) return
        lastUpdateMs = now
        try {
            val baseVol = 0.24f + throttle.coerceIn(0f, 1f) * 0.22f
            val targetVol = if (muted) 0f else (baseVol * volumeScale.coerceIn(0f, 1.25f))
            t.setVolume(targetVol)
            val norm = ((rpm - 650f) / 1400f).coerceIn(0f, 1.35f)
            val targetPitch = 0.72f + norm * 0.90f
            smoothedPitch += (targetPitch - smoothedPitch) * 0.22f
            val rate = (baseSampleRate * smoothedPitch).toInt().coerceIn(8000, 96000)
            t.playbackRate = rate
        } catch (_: Throwable) {
        }
    }

    fun stop() {
        stopped = true
        val t = track
        track = null
        try {
            t?.pause()
            t?.flush()
            t?.stop()
            t?.release()
        } catch (_: Throwable) {
        }
    }

    private fun decodeOggToPcm(path: String): Triple<ShortArray, Int, Int>? {
        val extractor = MediaExtractor()
        var codec: MediaCodec? = null
        try {
            extractor.setDataSource(path)
            var trackIndex = -1
            var format: MediaFormat? = null
            for (i in 0 until extractor.trackCount) {
                val f = extractor.getTrackFormat(i)
                val mime = f.getString(MediaFormat.KEY_MIME) ?: continue
                if (mime.startsWith("audio/")) {
                    trackIndex = i
                    format = f
                    break
                }
            }
            if (trackIndex < 0 || format == null) return null
            extractor.selectTrack(trackIndex)
            val mime = format.getString(MediaFormat.KEY_MIME) ?: return null
            val sampleRate = format.getInteger(MediaFormat.KEY_SAMPLE_RATE)
            val channels = format.getInteger(MediaFormat.KEY_CHANNEL_COUNT).coerceIn(1, 2)

            codec = MediaCodec.createDecoderByType(mime)
            codec.configure(format, null, null, 0)
            codec.start()

            val outBytes = ByteArrayOutputStream()
            val info = MediaCodec.BufferInfo()
            var inputDone = false
            var outputDone = false
            val maxBytes = sampleRate * channels * 2 * 10 // cap at 10s for RAM safety

            while (!outputDone && outBytes.size() < maxBytes) {
                if (!inputDone) {
                    val inIdx = codec.dequeueInputBuffer(10_000)
                    if (inIdx >= 0) {
                        val buf = codec.getInputBuffer(inIdx)
                        if (buf != null) {
                            val sampleSize = extractor.readSampleData(buf, 0)
                            if (sampleSize < 0) {
                                codec.queueInputBuffer(
                                    inIdx, 0, 0, 0L, MediaCodec.BUFFER_FLAG_END_OF_STREAM
                                )
                                inputDone = true
                            } else {
                                codec.queueInputBuffer(inIdx, 0, sampleSize, extractor.sampleTime, 0)
                                extractor.advance()
                            }
                        }
                    }
                }
                val outIdx = codec.dequeueOutputBuffer(info, 10_000)
                if (outIdx >= 0) {
                    if (info.size > 0) {
                        val outBuf = codec.getOutputBuffer(outIdx)
                        if (outBuf != null) {
                            val chunk = ByteArray(info.size)
                            outBuf.position(info.offset)
                            outBuf.get(chunk, 0, info.size)
                            outBytes.write(chunk)
                        }
                    }
                    codec.releaseOutputBuffer(outIdx, false)
                    if ((info.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM) != 0) {
                        outputDone = true
                    }
                } else if (outIdx == MediaCodec.INFO_TRY_AGAIN_LATER && inputDone) {
                    break
                }
            }

            val raw = outBytes.toByteArray()
            val sampleCount = raw.size / 2
            if (sampleCount == 0) return null
            val pcm = ShortArray(sampleCount)
            ByteBuffer.wrap(raw).order(ByteOrder.LITTLE_ENDIAN).asShortBuffer().get(pcm)
            return Triple(pcm, sampleRate, channels)
        } finally {
            try {
                codec?.stop()
                codec?.release()
            } catch (_: Throwable) {
            }
            try {
                extractor.release()
            } catch (_: Throwable) {
            }
        }
    }

    /**
     * Trims leading/trailing silence and applies a short equal-power crossfade between tail
     * and head so `AudioTrack.MODE_STATIC` loops with zero audible pause or click.
     */
    private fun makeSeamlessLoop(pcm: ShortArray, sampleRate: Int, channels: Int): ByteArray {
        val frames = pcm.size / channels
        val threshold = 240
        var startFrame = 0
        while (startFrame < frames) {
            var loud = false
            for (c in 0 until channels) {
                if (abs(pcm[startFrame * channels + c].toInt()) > threshold) loud = true
            }
            if (loud) break
            startFrame++
        }
        var endFrame = frames - 1
        while (endFrame > startFrame) {
            var loud = false
            for (c in 0 until channels) {
                if (abs(pcm[endFrame * channels + c].toInt()) > threshold) loud = true
            }
            if (loud) break
            endFrame--
        }
        val trimmedFrames = endFrame - startFrame + 1
        if (trimmedFrames <= 64) return ByteArray(0)

        val xfadeFrames = (sampleRate / 40).coerceAtMost(trimmedFrames / 4) // ~25 ms
        val outFrames = trimmedFrames - xfadeFrames
        val out = ByteArray(outFrames * channels * 2)
        val bb = ByteBuffer.wrap(out).order(ByteOrder.LITTLE_ENDIAN).asShortBuffer()

        for (f in 0 until outFrames) {
            for (c in 0 until channels) {
                val s = if (f < xfadeFrames) {
                    val a = f.toFloat() / xfadeFrames.toFloat()
                    val head = pcm[(startFrame + f) * channels + c].toFloat()
                    val tail = pcm[(startFrame + outFrames + f) * channels + c].toFloat()
                    val wHead = sin(a * (Math.PI / 2.0)).toFloat()
                    val wTail = cos(a * (Math.PI / 2.0)).toFloat()
                    (head * wHead + tail * wTail).toInt().coerceIn(-32768, 32767).toShort()
                } else {
                    pcm[(startFrame + f) * channels + c]
                }
                bb.put(s)
            }
        }
        return out
    }
}
