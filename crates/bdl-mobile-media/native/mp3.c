// SPDX-License-Identifier: MIT
// Decode only requested standalone MP3 outputs. Encode and attach the cover
// in one pass; no intermediate MP3 or decoded audio is written to storage.
#include "media.h"
#include <libavutil/audio_fifo.h>
#include <libswresample/swresample.h>

typedef struct {
    Job *job;
    AVCodecContext *decoder, *encoder;
    AVFrame *input, *converted, *frame;
    AVPacket *packet;
    AVAudioFifo *fifo;
    SwrContext *resampler;
    int64_t pts;
} Audio;

#define TRY(call) do { int result = (call); if (result < 0) return result; } while (0)

static int send_samples(Audio *a, AVFrame *frame) {
    TRY(avcodec_send_frame(a->encoder, frame));
    AVStream *stream = a->job->tracks[AUDIO].dst;
    for (;;) {
        int ret = avcodec_receive_packet(a->encoder, a->packet);
        if (ret == AVERROR(EAGAIN) || ret == AVERROR_EOF) return 0;
        if (ret < 0) return ret;
        av_packet_rescale_ts(a->packet, a->encoder->time_base, stream->time_base);
        a->packet->stream_index = stream->index;
        // The optional picture is already written. Only audio follows, so
        // there is no other stream to wait for in the interleaving queue.
        int written = av_write_frame(a->job->output, a->packet);
        av_packet_unref(a->packet);
        if (written < 0) return written;
    }
}

static int drain(Audio *a, int last) {
    const int frame_size = a->encoder->frame_size;
    while (av_audio_fifo_size(a->fifo) >= (last ? 1 : frame_size)) {
        AVFrame *frame = a->frame;
        frame->nb_samples = frame_size;
        TRY(av_frame_make_writable(frame));
        int count = av_audio_fifo_read(a->fifo, (void **)frame->extended_data, frame_size);
        if (count <= 0) return count < 0 ? count : AVERROR_INVALIDDATA;
        frame->nb_samples = count;
        frame->pts = a->pts;
        a->pts += count;
        TRY(send_samples(a, frame));
    }
    return 0;
}

static int set_output(Audio *a, AVFrame *frame) {
    frame->format = a->encoder->sample_fmt;
    frame->sample_rate = a->encoder->sample_rate;
    return av_channel_layout_copy(&frame->ch_layout, &a->encoder->ch_layout);
}

static int convert(Audio *a, AVFrame *input) {
    AVFrame *out = a->converted;
    av_frame_unref(out);
    TRY(set_output(a, out));
    TRY(swr_convert_frame(a->resampler, out, input));
    if (!out->nb_samples) return 0;
    int n = av_audio_fifo_write(a->fifo, (void **)out->extended_data, out->nb_samples);
    if (n != out->nb_samples) return n < 0 ? n : AVERROR(ENOMEM);
    return drain(a, 0);
}

static int read_samples(Audio *a, AVPacket *packet) {
    TRY(avcodec_send_packet(a->decoder, packet));
    for (;;) {
        int ret = avcodec_receive_frame(a->decoder, a->input);
        if (ret == AVERROR_EOF || ret == AVERROR(EAGAIN)) return 0;
        if (ret < 0) return ret;
        TRY(convert(a, a->input));
    }
}

static int prepare_cover(Job *job, const char *path) {
    TRY(bdl_input(job, VIDEO, path));
    Track *cover = &job->tracks[VIDEO];
    enum AVCodecID codec = cover->src->codecpar->codec_id;
    if (codec != AV_CODEC_ID_MJPEG && codec != AV_CODEC_ID_PNG) return AVERROR_INVALIDDATA;
    cover->dst = avformat_new_stream(job->output, NULL);
    if (!cover->dst) return AVERROR(ENOMEM);
    TRY(avcodec_parameters_copy(cover->dst->codecpar, cover->src->codecpar));
    cover->dst->disposition = AV_DISPOSITION_ATTACHED_PIC;
    TRY(av_dict_set(&cover->dst->metadata, "title", "Cover", 0));
    TRY(av_dict_set(&cover->dst->metadata, "comment", "Cover (front)", 0));
    int ret = bdl_next(job, VIDEO);
    return ret == 1 ? 0 : (ret < 0 ? ret : AVERROR_INVALIDDATA);
}

static int prepare_audio(Audio *a) {
    Track *track = &a->job->tracks[AUDIO];
    const AVCodec *decoder = avcodec_find_decoder(track->src->codecpar->codec_id);
    const AVCodec *encoder = avcodec_find_encoder_by_name("libmp3lame");
    if (!decoder) return AVERROR_DECODER_NOT_FOUND;
    if (!encoder) return AVERROR_ENCODER_NOT_FOUND;
    a->decoder = avcodec_alloc_context3(decoder);
    a->encoder = avcodec_alloc_context3(encoder);
    if (!a->decoder || !a->encoder) return AVERROR(ENOMEM);
    AVCodecContext *dec = a->decoder, *enc = a->encoder;
    TRY(avcodec_parameters_to_context(dec, track->src->codecpar));
    dec->pkt_timebase = track->src->time_base;
    TRY(avcodec_open2(dec, decoder, NULL));
    if (dec->sample_rate <= 0 || dec->ch_layout.nb_channels < 1) return AVERROR_INVALIDDATA;
    av_channel_layout_default(&enc->ch_layout, FFMIN(2, dec->ch_layout.nb_channels));
    enc->sample_fmt = AV_SAMPLE_FMT_FLTP;
    enc->sample_rate = 44100;
    const int *rates = NULL;
    int count = 0;
    TRY(avcodec_get_supported_config(enc, encoder, AV_CODEC_CONFIG_SAMPLE_RATE, 0,
                                     (const void **)&rates, &count));
    for (int i = 0; i < count; ++i) {
        if (abs(rates[i] - dec->sample_rate) < abs(enc->sample_rate - dec->sample_rate))
            enc->sample_rate = rates[i];
    }
    enc->time_base = (AVRational){1, enc->sample_rate};
    enc->flags |= AV_CODEC_FLAG_QSCALE;
    enc->global_quality = 2 * FF_QP2LAMBDA;
    TRY(avcodec_open2(enc, encoder, NULL));
    if (enc->frame_size <= 0) return AVERROR_INVALIDDATA;
    track->dst = avformat_new_stream(a->job->output, NULL);
    if (!track->dst) return AVERROR(ENOMEM);
    track->dst->time_base = enc->time_base;
    TRY(avcodec_parameters_from_context(track->dst->codecpar, enc));
    TRY(swr_alloc_set_opts2(&a->resampler, &enc->ch_layout, enc->sample_fmt, enc->sample_rate,
                            &dec->ch_layout, dec->sample_fmt, dec->sample_rate, 0, NULL));
    TRY(swr_init(a->resampler));
    a->frame = av_frame_alloc();
    a->converted = av_frame_alloc();
    a->input = av_frame_alloc();
    a->packet = av_packet_alloc();
    a->fifo = av_audio_fifo_alloc(enc->sample_fmt, enc->ch_layout.nb_channels, enc->frame_size);
    if (!a->frame || !a->converted || !a->input || !a->packet || !a->fifo) return AVERROR(ENOMEM);
    TRY(set_output(a, a->frame));
    a->frame->nb_samples = enc->frame_size;
    return av_frame_get_buffer(a->frame, 0);
}

static int transcode(Audio *a, const char *cover) {
    Job *job = a->job;
    TRY(prepare_audio(a));
    if (cover) TRY(prepare_cover(job, cover));
    TRY(avformat_write_header(job->output, NULL));
    if (cover) {
        Track *t = &job->tracks[VIDEO];
        t->packet->stream_index = t->dst->index;
        t->packet->pts = t->packet->dts = 0;
        TRY(av_write_frame(job->output, t->packet));
    }
    for (;;) {
        int ret = bdl_next(job, AUDIO);
        if (ret < 0) return ret;
        if (!ret) break;
        TRY(read_samples(a, job->tracks[AUDIO].packet));
    }
    TRY(read_samples(a, NULL));
    do {
        TRY(convert(a, NULL));
    } while (a->converted->nb_samples);
    TRY(drain(a, 1));
    if (!a->pts) return AVERROR_INVALIDDATA;
    return send_samples(a, NULL);
}

int bdl_mp3(Job *job, const char *cover) {
    Audio a = { .job = job };
    int ret = transcode(&a, cover);
    av_packet_free(&a.packet);
    av_frame_free(&a.input);
    av_frame_free(&a.converted);
    av_frame_free(&a.frame);
    swr_free(&a.resampler);
    if (a.fifo) av_audio_fifo_free(a.fifo);
    avcodec_free_context(&a.encoder);
    avcodec_free_context(&a.decoder);
    return ret;
}
