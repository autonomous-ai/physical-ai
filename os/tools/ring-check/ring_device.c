/* A ring's device that is none: /dev/spidev3.0 in user space (CUSE), for the check beside it. It takes the settings a
 * ring's owner makes, as the real one does, and writes each frame it is given to FILE as one line: when, in
 * microseconds on the monotonic clock, and the red, green and blue of each of the 32 lights.
 *
 *     ring_device FILE        (as root; in the foreground until it is stopped)
 */
#define FUSE_USE_VERSION 31
#include <cuse_lowlevel.h>
#include <errno.h>
#include <linux/spi/spidev.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <time.h>

enum { PRIMER = 10, LIGHTS = 32 };
static FILE *film;
static uint8_t bits = 8, lsb;
static uint32_t speed = 6400000, mode;

static void opened(fuse_req_t req, struct fuse_file_info *info) { fuse_reply_open(req, info); }

static int one(const unsigned char *at) {
    int value = 0;
    for (int bit = 0; bit < 8; bit++) value = value << 1 | (at[bit] == 0xFC);
    return value;
}

static void wrote(fuse_req_t req, const char *buf, size_t size, off_t off, struct fuse_file_info *info) {
    (void)off, (void)info;
    const unsigned char *frame = (const unsigned char *)buf;
    struct timespec now;
    if (size >= PRIMER + LIGHTS * 24) {
        clock_gettime(CLOCK_MONOTONIC, &now);
        fprintf(film, "%lld", now.tv_sec * 1000000LL + now.tv_nsec / 1000);
        for (int n = 0; n < LIGHTS; n++) {
            const unsigned char *light = frame + PRIMER + n * 24;
            fprintf(film, " %d,%d,%d", one(light + 8), one(light), one(light + 16));
        }
        fputc('\n', film);
        fflush(film);
    }
    fuse_reply_write(req, size);
}

/* Each setting is a number of 1 or 4 bytes, said (WR) or asked for (RD). */
static void set(fuse_req_t req, unsigned cmd, void *arg, struct fuse_file_info *info, unsigned flags, const void *in,
                size_t in_size, size_t out_size) {
    (void)arg, (void)info, (void)flags;
    static const struct { int nr; void *at; size_t size; } settings[] = {
        {1, &mode, 1}, {2, &lsb, 1}, {3, &bits, 1}, {4, &speed, 4}, {5, &mode, 4}};
    for (size_t n = 0; _IOC_TYPE(cmd) == SPI_IOC_MAGIC && n < sizeof settings / sizeof *settings; n++) {
        if (_IOC_NR(cmd) != (unsigned)settings[n].nr || _IOC_SIZE(cmd) != settings[n].size) continue;
        if (_IOC_DIR(cmd) == _IOC_WRITE && in_size >= settings[n].size) {
            memcpy(settings[n].at, in, settings[n].size);
            fuse_reply_ioctl(req, 0, NULL, 0);
            return;
        }
        if (_IOC_DIR(cmd) == _IOC_READ && out_size >= settings[n].size) {
            fuse_reply_ioctl(req, 0, settings[n].at, settings[n].size);
            return;
        }
    }
    fuse_reply_err(req, ENOTTY);
}

int main(int argc, char **argv) {
    if (argc != 2 || !(film = fopen(argv[1], "w"))) return fprintf(stderr, "usage: ring_device FILE\n"), 1;
    char *run[] = {argv[0], "-f"};
    const char *name[] = {"DEVNAME=spidev3.0"};
    const struct cuse_info device = {.dev_info_argc = 1, .dev_info_argv = name};
    const struct cuse_lowlevel_ops does = {.open = opened, .write = wrote, .ioctl = set};
    return cuse_lowlevel_main(2, run, &device, &does, NULL);
}
