// SPDX-License-Identifier: MIT
#pragma once
#include <errno.h>
#include <libavcodec/avcodec.h>
#include <libavformat/avformat.h>
#include <libavutil/error.h>
#include <libavutil/mem.h>

enum { VIDEO, AUDIO, TRACKS };

typedef struct {
    AVFormatContext *input;
    AVStream *src;
    AVStream *dst;
    AVPacket *packet;
} Track;

typedef struct {
    AVFormatContext *output;
    Track tracks[TRACKS];
} Job;

int bdl_input(Job *job, int kind, const char *path);
int bdl_next(Job *job, int kind);
