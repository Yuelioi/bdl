// SPDX-License-Identifier: MIT
#include "media.h"
#include <string.h>

Job *bdl_create(void) {
    return av_mallocz(sizeof(Job));
}

void bdl_free(Job *job) {
    for (int i = 0; i < TRACKS; ++i) {
        av_packet_free(&job->tracks[i].packet);
        avformat_close_input(&job->tracks[i].input);
    }
    if (job->output) {
        avio_closep(&job->output->pb);
        avformat_free_context(job->output);
    }
    av_free(job);
}

void bdl_error(int code, char *message, size_t len) {
    av_strerror(code, message, len);
}

int bdl_output(Job *job, const char *format, int fd) {
    int ret = avformat_alloc_output_context2(&job->output, NULL, format, NULL);
    if (ret < 0) return ret;
    AVFormatContext *out = job->output;
    // As on desktop, allow MOV to retain Dolby Vision configuration records.
    if (!strcmp(format, "mp4")) out->strict_std_compliance = FF_COMPLIANCE_UNOFFICIAL;
    AVDictionary *options = NULL;
    ret = av_dict_set_int(&options, "fd", fd, 0);
    if (ret >= 0) ret = avio_open2(&out->pb, "fd:", AVIO_FLAG_WRITE, NULL, &options);
    av_dict_free(&options);
    return ret;
}

int bdl_input(Job *job, int kind, const char *path) {
    Track *t = &job->tracks[kind];
    int ret = avformat_open_input(&t->input, path, NULL, NULL);
    if (ret < 0) return ret;
    ret = avformat_find_stream_info(t->input, NULL);
    if (ret < 0) return ret;
    // No decoder requested: video is copied even when the APK has no decoder.
    ret = av_find_best_stream(t->input, kind == VIDEO ? AVMEDIA_TYPE_VIDEO : AVMEDIA_TYPE_AUDIO,
                              -1, -1, NULL, 0);
    if (ret < 0) return ret;
    t->src = t->input->streams[ret];
    t->packet = av_packet_alloc();
    return t->packet ? 0 : AVERROR(ENOMEM);
}

int bdl_header(Job *job) {
    for (int i = 0; i < TRACKS; ++i) {
        Track *t = &job->tracks[i];
        if (!t->input) continue;
        t->dst = avformat_new_stream(job->output, NULL);
        if (!t->dst) return AVERROR(ENOMEM);
        int ret = avcodec_parameters_copy(t->dst->codecpar, t->src->codecpar);
        if (ret < 0) return ret;
        t->dst->codecpar->codec_tag = 0;
        t->dst->time_base = t->src->time_base;
        t->dst->avg_frame_rate = t->src->avg_frame_rate;
        t->dst->sample_aspect_ratio = t->src->sample_aspect_ratio;
    }
    return avformat_write_header(job->output, NULL);
}

int bdl_next(Job *job, int kind) {
    Track *t = &job->tracks[kind];
    for (;;) {
        av_packet_unref(t->packet);
        int ret = av_read_frame(t->input, t->packet);
        if (ret == AVERROR_EOF) {
            int error = t->input->pb->error;
            return error < 0 && error != AVERROR_EOF ? error : 0;
        }
        if (ret < 0) return ret;
        if (t->packet->stream_index == t->src->index) return 1;
    }
}

static int64_t timestamp(const AVPacket *p) {
    return p->dts == AV_NOPTS_VALUE ? p->pts : p->dts;
}

int bdl_video_first(Job *job) {
    Track *v = &job->tracks[VIDEO], *a = &job->tracks[AUDIO];
    int64_t vt = timestamp(v->packet), at = timestamp(a->packet);
    if (at == AV_NOPTS_VALUE) return 1;
    if (vt == AV_NOPTS_VALUE) return 0;
    return av_compare_ts(vt, v->src->time_base, at, a->src->time_base) <= 0;
}

int bdl_copy_packet(Job *job, int kind) {
    Track *t = &job->tracks[kind];
    av_packet_rescale_ts(t->packet, t->src->time_base, t->dst->time_base);
    t->packet->stream_index = t->dst->index;
    t->packet->pos = -1;
    return av_interleaved_write_frame(job->output, t->packet);
}

int bdl_finish(Job *job) {
    int ret = av_write_trailer(job->output);
    int closed = avio_closep(&job->output->pb);
    return ret < 0 ? ret : closed;
}
