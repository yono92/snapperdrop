// Synthetic opaque green frames on the private graph in test-pipewire.sh.
#include <pipewire/pipewire.h>
#include <spa/param/video/format-utils.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

enum { WIDTH = 400, HEIGHT = 240, STRIDE = WIDTH * 4, SIZE = HEIGHT * STRIDE };
static struct pw_stream *stream;

static void configure(void *unused, uint32_t id, const struct spa_pod *format) {
    if (!format || id != SPA_PARAM_Format) return;
    uint8_t data[1024];
    struct spa_pod_builder b = SPA_POD_BUILDER_INIT(data, sizeof(data));
    const struct spa_pod *params[] = {
        spa_pod_builder_add_object(&b, SPA_TYPE_OBJECT_ParamBuffers, SPA_PARAM_Buffers,
            SPA_PARAM_BUFFERS_buffers, SPA_POD_CHOICE_RANGE_Int(8, 2, 16),
            SPA_PARAM_BUFFERS_blocks, SPA_POD_Int(1),
            SPA_PARAM_BUFFERS_size, SPA_POD_Int(SIZE),
            SPA_PARAM_BUFFERS_stride, SPA_POD_Int(STRIDE),
            SPA_PARAM_BUFFERS_dataType, SPA_POD_CHOICE_FLAGS_Int(1 << SPA_DATA_MemFd))
    };
    pw_stream_update_params(stream, params, 1);
}

static void process(void *unused) {
    struct pw_buffer *buffer = pw_stream_dequeue_buffer(stream);
    if (!buffer) return;
    struct spa_data *d = buffer->buffer->datas;
    if (d->data && d->maxsize >= SIZE) {
        uint8_t *pixels = d->data;
        for (int i = 0; i < SIZE; i += 4) {
            pixels[i] = pixels[i + 2] = 0;
            pixels[i + 1] = pixels[i + 3] = 255;
        }
        d->chunk->offset = 0;
        d->chunk->stride = STRIDE;
        d->chunk->size = SIZE;
    }
    pw_stream_queue_buffer(stream, buffer);
}

static void tick(void *unused, uint64_t expirations) {
    if (pw_stream_get_state(stream, NULL) == PW_STREAM_STATE_STREAMING)
        pw_stream_trigger_process(stream);
}

int main(void) {
    const char *root = getenv("SNAPPERDROP_PIPEWIRE_LAB");
    const char *runtime = getenv("PIPEWIRE_RUNTIME_DIR");
    if (!root || !runtime || strncmp(root, "/tmp/snapperdrop-pw.", sizeof("/tmp/snapperdrop-pw.") - 1) || strcmp(root, runtime)) return 1;
    pw_init(NULL, NULL);
    struct pw_main_loop *main_loop = pw_main_loop_new(NULL);
    if (!main_loop) return 1;
    struct pw_loop *loop = pw_main_loop_get_loop(main_loop);
    static const struct pw_stream_events events = {
        PW_VERSION_STREAM_EVENTS, .process = process, .param_changed = configure
    };
    stream = pw_stream_new_simple(loop, "SnapperFixture", pw_properties_new(
        PW_KEY_MEDIA_TYPE, "Video", PW_KEY_MEDIA_CLASS, "Video/Source",
        PW_KEY_NODE_NAME, "SnapperFixture", NULL), &events, NULL);
    if (!stream) return 1;
    uint8_t mem[1024];
    struct spa_pod_builder b = SPA_POD_BUILDER_INIT(mem, sizeof(mem));
    struct spa_video_info_raw info = {
        .format = SPA_VIDEO_FORMAT_RGBA, .size = SPA_RECTANGLE(WIDTH, HEIGHT),
        .framerate = SPA_FRACTION(15, 1)
    };
    const struct spa_pod *params[] = {spa_format_video_raw_build(&b, SPA_PARAM_EnumFormat, &info)};
    if (pw_stream_connect(stream, PW_DIRECTION_OUTPUT, PW_ID_ANY,
            PW_STREAM_FLAG_DRIVER | PW_STREAM_FLAG_MAP_BUFFERS, params, 1) < 0) return 1;
    struct spa_source *timer = pw_loop_add_timer(loop, tick, NULL);
    struct timespec rate = {0, 66666666};
    if (!timer || pw_loop_update_timer(loop, timer, &rate, &rate, false) < 0) return 1;
    return pw_main_loop_run(main_loop);
}
