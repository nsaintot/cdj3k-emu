// SPDX-License-Identifier: MIT OR Apache-2.0
/*
 * cfgd.c - the guest config daemon for the cdj3k.cfg virtio-serial port.
 *
 * The port is one bidirectional channel between the guest and the cdj3k-emu
 * UI process. cfgd also exposes /sys/module/virtio_snd/parameters for live
 * tuning and pushes latency telemetry.
 *
 * The protocol is line-based ASCII; each line ends in '\n'.
 *
 *   Host to guest:
 *     usb attach              Run /usr/sbin/usb-external-attach.sh.
 *     usb detach [<n>]        Notify the app through /proc/udev_usb1, wait
 *                             for it to close its files, sync and unmount
 *                             /media/usb/sd*, then answer usb_detached [<n>].
 *     set <name> <value>      Write <value> to an allowed sysfs parameter.
 *     get <name>              Answer with a `param` line.
 *     pc_link on|off          Start or stop cdj3k-pc-link-bridge.service, so
 *                             that the HID and MIDI endpoints of the gadget on
 *                             dummy_hcd start or stop forwarding over
 *                             cdj3k.usb-link. This emulates plugging or
 *                             unplugging the USB-B cable.
 *     mods status             Send the mods report.
 *     mods log <name>         Send a mod's journal for this boot.
 *     ping                    Answer with `pong usb_detached`.
 *
 *   Guest to host:
 *     usb_detached [<n>]      The answer to usb detach, once the drive is
 *                             unmounted, with the request's number if it had
 *                             one.
 *     pong usb_detached       The answer to ping; the word says that this
 *                             cfgd answers usb detach.
 *     usb_state <0|1>         Sent when a USB hook script signals cfgd with
 *                             SIGUSR1 or SIGUSR2 (see below).
 *     param <name> <value>    The answer to get or set. The value is `?` for
 *                             a parameter that is unknown or not writable, and
 *                             `!` when the read or write failed.
 *     pc_link <on|off>        The answer to pc_link; `on_failed` or
 *                             `off_failed` when systemctl failed, and `?` for
 *                             an unknown argument.
 *     latency <g>,<h>,<t>     Pushed every LATENCY_PERIOD_MS.
 *     mods off                This boot has no mods.
 *     mods pending            The mods runner has not finished.
 *     mods begin / mod <name> script <rc|timeout|none>
 *       libs <n> / mods end   The runner's report, one `mod` line per mod.
 *     log_begin <name> / log <name> <line>… / log_end <name>
 *                             The answer to `mods log`, once per request.
 *
 *   The mods report is sent when it changes (checked every
 *   LATENCY_PERIOD_MS) and on `mods status`, so a host that connects late
 *   gets it by asking once.
 *
 * Signals from guest scripts:
 *
 *   Linux allows one opener per virtio-serial port, and cfgd holds the cfg
 *   port open O_RDWR, so another process that opens it gets EBUSY. The USB
 *   hook scripts therefore signal cfgd, and cfgd sends the line:
 *
 *     SIGUSR1   usb_state 0   (eject started in the guest)
 *     SIGUSR2   usb_state 1   (attach)
 *
 *   The scripts run, for example, `kill -USR1 $(pidof cdj3k-cfgd)`. The host
 *   acts only on the eject, because it already knows when it started an
 *   attach.
 */

#define _GNU_SOURCE
#include <ctype.h>
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <signal.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <dirent.h>
#include <limits.h>
#include <sys/mount.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

#define LATENCY_PERIOD_MS 3000

#define VPORT_NAME       "cdj3k.cfg"
#define VPORT_SYS_GLOB   "/sys/class/virtio-ports/"
#define USB_ATTACH       "/usr/sbin/usb-external-attach.sh"
#define SYSFS_DIR        "/sys/module/virtio_snd/parameters/"
#define LATENCY_FILE     SYSFS_DIR "audio_latency_ms"
#define MODS_MANIFEST    "/opt/cdj3k-mods/manifest"
#define MODS_STATUS      "/run/cdj3k-mods/status"
#define MODS_LOG_LINES   500

/* The sysfs parameters that cfgd exposes. Any other name is rejected with
 * `param <name> ?`, so a host bug cannot write arbitrary kernel parameters. */
struct param_def {
    const char *name;
    int writable;
};
static const struct param_def PARAMS[] = {
    { "audio_sync_enabled",  1 },
    { "link_pos_offset_ms",  1 },
    { "audio_latency_ms",    0 },  /* Read-only; also pushed every 3 s as a latency line. */
};
#define N_PARAMS (sizeof(PARAMS) / sizeof(PARAMS[0]))

static volatile sig_atomic_t g_stop;
static volatile sig_atomic_t g_emit_state_0;
static volatile sig_atomic_t g_emit_state_1;
static int g_port_fd = -1;

static void on_signal(int sig) { (void)sig; g_stop = 1; }
static void on_usr1(int sig)   { (void)sig; g_emit_state_0 = 1; }
static void on_usr2(int sig)   { (void)sig; g_emit_state_1 = 1; }

static long now_ms(void)
{
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (long)ts.tv_sec * 1000 + ts.tv_nsec / 1000000;
}

static int open_port_blocking(void)
{
    char path[128];
    snprintf(path, sizeof(path), "/dev/virtio-ports/%s", VPORT_NAME);
    for (;;) {
        if (g_stop) return -1;
        int fd = open(path, O_RDWR | O_CLOEXEC);
        if (fd >= 0) return fd;
        struct timespec ts = { .tv_sec = 1, .tv_nsec = 0 };
        nanosleep(&ts, NULL);
    }
}

/* Write one line atomically; virtio-serial keeps a write of up to PIPE_BUF
 * bytes atomic. */
static void emit(const char *fmt, ...)
{
    if (g_port_fd < 0) return;
    char buf[512];
    va_list ap;
    va_start(ap, fmt);
    int n = vsnprintf(buf, sizeof(buf), fmt, ap);
    va_end(ap);
    if (n <= 0) return;
    /* A line cut short to fit the buffer still ends in a newline. */
    if (n >= (int)sizeof(buf)) n = (int)sizeof(buf) - 1;
    if (buf[n - 1] != '\n') {
        if (n == (int)sizeof(buf) - 1) n--;
        buf[n++] = '\n';
    }
    ssize_t w = write(g_port_fd, buf, (size_t)n);
    (void)w;
}

static const struct param_def *find_param(const char *name)
{
    for (size_t i = 0; i < N_PARAMS; i++) {
        if (strcmp(PARAMS[i].name, name) == 0) return &PARAMS[i];
    }
    return NULL;
}

/* Read a small sysfs file whole. On success, returns a malloc'd
 * NUL-terminated string without the trailing newline. */
static char *read_sysfs(const char *name)
{
    char path[256];
    snprintf(path, sizeof(path), "%s%s", SYSFS_DIR, name);
    int fd = open(path, O_RDONLY | O_CLOEXEC);
    if (fd < 0) return NULL;
    char buf[256] = {0};
    ssize_t n = read(fd, buf, sizeof(buf) - 1);
    close(fd);
    if (n <= 0) return NULL;
    while (n > 0 && (buf[n - 1] == '\n' || buf[n - 1] == ' ')) {
        buf[--n] = '\0';
    }
    return strdup(buf);
}

static int write_sysfs(const char *name, const char *value)
{
    char path[256];
    snprintf(path, sizeof(path), "%s%s", SYSFS_DIR, name);
    int fd = open(path, O_WRONLY | O_CLOEXEC);
    if (fd < 0) return -1;
    size_t len = strlen(value);
    ssize_t w = write(fd, value, len);
    close(fd);
    return (w == (ssize_t)len) ? 0 : -1;
}

#define USB_MNT_ROOT "/media/usb/"
#define USB_MNT_PREFIX USB_MNT_ROOT "sd"
#define USB_MOUNTS_MAX 32
#define MNT_PATH_MAX 256
#define DETACH_WAIT_MS 5000

/* True when a process holds a file under /media/usb/sd*. */
static int usb_files_open(void)
{
    DIR *proc = opendir("/proc");
    if (!proc) {
        return 0;
    }
    int found = 0;
    struct dirent *p;
    while (!found && (p = readdir(proc))) {
        if (!isdigit((unsigned char)p->d_name[0])) {
            continue;
        }
        char fd_dir[sizeof("/proc//fd") + NAME_MAX];
        snprintf(fd_dir, sizeof(fd_dir), "/proc/%s/fd", p->d_name);
        DIR *fds = opendir(fd_dir);
        if (!fds) {
            continue;
        }
        struct dirent *f;
        while ((f = readdir(fds))) {
            char link[PATH_MAX], target[PATH_MAX];
            snprintf(link, sizeof(link), "%s/%s", fd_dir, f->d_name);
            ssize_t n = readlink(link, target, sizeof(target) - 1);
            if (n <= 0) {
                continue;
            }
            target[n] = '\0';
            if (strncmp(target, USB_MNT_PREFIX, strlen(USB_MNT_PREFIX)) == 0) {
                found = 1;
                break;
            }
        }
        closedir(fds);
    }
    closedir(proc);
    return found;
}

/* Read the mount points under /media/usb/sd* in mount order. Returns the
 * count; *nested is set when one of them lies inside another, such as the
 * streaming cache directories that the XDJ-AZ binds onto the drive. */
static int usb_mounts(char mnts[][MNT_PATH_MAX], int max, int *nested)
{
    *nested = 0;
    FILE *fp = fopen("/proc/mounts", "r");
    if (!fp) {
        return 0;
    }
    char line[512];
    int n = 0;
    while (n < max && fgets(line, sizeof(line), fp)) {
        char dev[128];
        /* The widths are sizeof(dev) - 1 and MNT_PATH_MAX - 1. */
        if (sscanf(line, "%127s %255s", dev, mnts[n]) != 2) {
            continue;
        }
        if (strncmp(mnts[n], USB_MNT_PREFIX, strlen(USB_MNT_PREFIX)) != 0) {
            continue;
        }
        if (strchr(mnts[n] + strlen(USB_MNT_ROOT), '/')) {
            *nested = 1;
        }
        n++;
    }
    fclose(fp);
    return n;
}

/* Eject the USB drive before the host swaps the medium:
 *   1. Tell the app through /proc/udev_usb1, which it polls about once a
 *      second. "umount /dev/sdb" is the line the hardware eject path writes.
 *   2. Wait up to DETACH_WAIT_MS for the app to close its files and remove
 *      the mounts it placed inside the drive.
 *   3. Sync, then unmount, innermost first. A lazy unmount is the fallback
 *      for a mount that stays busy.
 *   4. Send usb_detached with the request's number, if any; the host waits
 *      for it before it swaps the medium.
 * Data still unwritten at the swap is written to the next medium in the slot
 * or lost, which corrupts the file system. */
static void detach_usb(const char *seq)
{
    int fd = open("/proc/udev_usb1", O_WRONLY | O_CLOEXEC);
    if (fd >= 0) {
        static const char msg[] = "umount /dev/sdb";
        ssize_t w = write(fd, msg, sizeof(msg) - 1);
        (void)w;
        close(fd);
    }

    static char mnts[USB_MOUNTS_MAX][MNT_PATH_MAX];
    int nested;
    long deadline = now_ms() + DETACH_WAIT_MS;
    for (;;) {
        usb_mounts(mnts, USB_MOUNTS_MAX, &nested);
        if ((!usb_files_open() && !nested) || now_ms() >= deadline) {
            break;
        }
        struct timespec ts = {.tv_sec = 0, .tv_nsec = 100L * 1000 * 1000};
        nanosleep(&ts, NULL);
    }

    sync();
    int n = usb_mounts(mnts, USB_MOUNTS_MAX, &nested);
    for (int i = n - 1; i >= 0; i--) {
        if (umount2(mnts[i], 0) == 0) {
            continue;
        }
        fprintf(stderr, "cfgd: %s is busy (%s); detaching it lazily\n", mnts[i], strerror(errno));
        sync();
        umount2(mnts[i], MNT_DETACH);
    }
    sync();
    if (*seq) {
        emit("usb_detached %s", seq);
    } else {
        emit("usb_detached");
    }
}

static void handle_usb(const char *arg)
{
    static const char detach[] = "detach";
    const size_t detach_len = sizeof(detach) - 1;

    if (strcmp(arg, "attach") == 0) {
        pid_t pid = fork();
        if (pid == 0) {
            execl(USB_ATTACH, USB_ATTACH, (char *)NULL);
            _exit(127);
        }
        if (pid > 0) {
            int status;
            waitpid(pid, &status, 0);
        }
    } else if (strncmp(arg, detach, detach_len) == 0 &&
               (arg[detach_len] == '\0' || arg[detach_len] == ' ')) {
        /* No `usb_state 0` is sent here: this path answers an eject that the
         * host started, so the host already knows. Only an eject started in
         * the guest, where the EP122 eject button runs unbind-usb-device.sh,
         * needs to inform the host, and that script signals cfgd with
         * SIGUSR1. */
        const char *seq = arg + detach_len;
        while (*seq == ' ') {
            seq++;
        }
        detach_usb(seq);
    }
}

static void handle_set(const char *args)
{
    const char *space = strchr(args, ' ');
    if (!space) return;
    char name[64];
    size_t name_len = (size_t)(space - args);
    if (name_len == 0 || name_len >= sizeof(name)) return;
    memcpy(name, args, name_len);
    name[name_len] = '\0';
    const char *value = space + 1;

    const struct param_def *p = find_param(name);
    if (!p || !p->writable) {
        emit("param %s ?", name);
        return;
    }
    if (write_sysfs(name, value) == 0) {
        char *back = read_sysfs(name);
        if (back) {
            emit("param %s %s", name, back);
            free(back);
        }
    } else {
        emit("param %s !", name);
    }
}

/* Start or stop the PC Link bridge service. cfgd forks and execs systemctl,
 * so the service gets its credentials and capabilities from systemd. The
 * bridge unit has no [Install] section, so only a host toggle starts it. The
 * result goes back over the cfg port, so the host UI can show whether the
 * cable is connected without polling. */
static void handle_pc_link(const char *arg)
{
    const char *action;
    if (strcmp(arg, "on") == 0)        action = "start";
    else if (strcmp(arg, "off") == 0)  action = "stop";
    else {
        emit("pc_link ?");
        return;
    }
    pid_t pid = fork();
    if (pid < 0) {
        emit("pc_link %s_failed", arg);
        return;
    }
    if (pid == 0) {
        execl("/bin/systemctl", "systemctl", action,
              "cdj3k-pc-link-bridge.service", (char *)NULL);
        _exit(127);
    }
    int status = 0;
    waitpid(pid, &status, 0);
    if (WIFEXITED(status) && WEXITSTATUS(status) == 0) {
        emit("pc_link %s", arg);
    } else {
        emit("pc_link %s_failed", arg);
    }
}

static void handle_get(const char *name)
{
    const struct param_def *p = find_param(name);
    if (!p) {
        emit("param %s ?", name);
        return;
    }
    char *v = read_sysfs(name);
    if (v) {
        emit("param %s %s", name, v);
        free(v);
    } else {
        emit("param %s !", name);
    }
}

/* ---- mods ---------------------------------------------------------------- */

/* The state last sent, so that each tick sends only a change. */
static struct timespec g_mods_mtime;
static int g_mods_state = -1;   /* 0 off, 1 pending, 2 report */

static int mods_state(struct stat *st)
{
    if (access(MODS_MANIFEST, F_OK) != 0) return 0;
    if (stat(MODS_STATUS, st) != 0) return 1;
    return 2;
}

static void emit_mods(void)
{
    struct stat st = {0};
    int state = mods_state(&st);
    g_mods_state = state;
    g_mods_mtime = st.st_mtim;
    if (state == 0) { emit("mods off"); return; }
    if (state == 1) { emit("mods pending"); return; }
    FILE *fp = fopen(MODS_STATUS, "r");
    if (!fp) { emit("mods pending"); return; }
    emit("mods begin");
    char line[400];
    int whole = 1;
    while (fgets(line, sizeof(line), fp)) {
        /* A line longer than the buffer is skipped entirely. */
        int ends = strchr(line, '\n') != NULL || feof(fp);
        line[strcspn(line, "\n")] = '\0';
        if (whole && ends && strncmp(line, "mod ", 4) == 0) emit("%s", line);
        whole = ends;
    }
    fclose(fp);
    emit("mods end");
}

/* Send the mods report if it changed since it was last sent. */
static void poll_mods(void)
{
    struct stat st = {0};
    int state = mods_state(&st);
    if (state != g_mods_state ||
        st.st_mtim.tv_sec != g_mods_mtime.tv_sec ||
        st.st_mtim.tv_nsec != g_mods_mtime.tv_nsec) {
        emit_mods();
    }
}

static int valid_mod_name(const char *name)
{
    if (!*name || strlen(name) > 64) return 0;
    for (const char *c = name; *c; c++) {
        if (!((*c >= 'a' && *c <= 'z') || (*c >= '0' && *c <= '9') ||
              *c == '.' || *c == '_' || *c == '-')) return 0;
    }
    return 1;
}

/* The journal of the mod's unit for this boot, followed by the runner's
 * lines about the mod. */
static void emit_mod_log(const char *name)
{
    if (!valid_mod_name(name)) {
        emit("log_begin %.64s", name);
        emit("log_end %.64s", name);
        return;
    }
    emit("log_begin %s", name);
    char cmd[512];
    snprintf(cmd, sizeof(cmd),
             "echo '-- journalctl -u cdj3k-mod-%s.service, this boot --';"
             "journalctl -b -o cat --no-pager -u cdj3k-mod-%s.service | tail -n %d;"
             "echo '-- cdj3k-mods.service --';"
             "journalctl -b -o cat --no-pager -u cdj3k-mods.service"
             " | awk -v p='%s: ' 'index($0, p) == 1 { print substr($0, length(p) + 1) }'",
             name, name, MODS_LOG_LINES - 20, name);
    FILE *fp = popen(cmd, "r");
    if (fp) {
        char line[400];
        while (fgets(line, sizeof(line), fp)) {
            size_t len = strcspn(line, "\n");
            int whole = line[len] == '\n' || feof(fp);
            line[len] = '\0';
            /* A line longer than the buffer is sent truncated with "..."
             * appended, and the rest of that line is skipped. */
            emit(whole ? "log %s %s" : "log %s %s...", name, line);
            if (!whole) {
                int c;
                while ((c = fgetc(fp)) != EOF && c != '\n') {
                }
            }
        }
        pclose(fp);
    }
    emit("log_end %s", name);
}

static void handle_mods(const char *arg)
{
    if (strcmp(arg, "status") == 0) {
        emit_mods();
    } else if (strncmp(arg, "log ", 4) == 0) {
        emit_mod_log(arg + 4);
    }
}

static void dispatch_line(char *line)
{
    size_t n = strlen(line);
    while (n > 0 && (line[n - 1] == '\n' || line[n - 1] == '\r' ||
                     line[n - 1] == ' ' || line[n - 1] == '\t')) {
        line[--n] = '\0';
    }
    if (n == 0) return;

    /* Ignore the lines that cfgd itself sends (usb_state, param, latency).
     * The kernel does not loop them back on the O_RDWR port; this check is a
     * safeguard. */
    if (strncmp(line, "usb_state ", 10) == 0) return;
    if (strncmp(line, "param ", 6) == 0) return;
    if (strncmp(line, "latency ", 8) == 0) return;

    if (strncmp(line, "usb ", 4) == 0) {
        handle_usb(line + 4);
    } else if (strncmp(line, "set ", 4) == 0) {
        handle_set(line + 4);
    } else if (strncmp(line, "get ", 4) == 0) {
        handle_get(line + 4);
    } else if (strncmp(line, "pc_link ", 8) == 0) {
        handle_pc_link(line + 8);
    } else if (strncmp(line, "mods ", 5) == 0) {
        handle_mods(line + 5);
    } else if (strcmp(line, "ping") == 0) {
        emit("pong usb_detached");
    } else {
        fprintf(stderr, "cfgd: ignoring the unknown command '%s'\n", line);
    }
}

static void push_latency(void)
{
    char *v = read_sysfs("audio_latency_ms");
    if (!v) return;
    /* virtio_snd already emits "guest,host,total". */
    emit("latency %s", v);
    free(v);
}

int main(void)
{
    signal(SIGPIPE, SIG_IGN);
    signal(SIGINT, on_signal);
    signal(SIGTERM, on_signal);
    signal(SIGUSR1, on_usr1);
    signal(SIGUSR2, on_usr2);

    g_port_fd = open_port_blocking();
    if (g_port_fd < 0) return 1;
    fprintf(stderr, "cfgd: connected to /dev/virtio-ports/%s (fd %d)\n",
            VPORT_NAME, g_port_fd);

    /* Push the initial state so the host does not have to ask for it. */
    push_latency();

    char rx[1024];
    size_t rx_n = 0;
    long next_push = now_ms() + LATENCY_PERIOD_MS;

    while (!g_stop) {
        /* Send the lines that the signal handlers requested before blocking
         * in poll(). SIGUSR1 and SIGUSR2 interrupt poll() with EINTR, and the
         * EINTR branch continues the loop back to this point. */
        if (g_emit_state_0) { g_emit_state_0 = 0; emit("usb_state 0"); }
        if (g_emit_state_1) { g_emit_state_1 = 0; emit("usb_state 1"); }

        long now = now_ms();
        long timeout = next_push - now;
        if (timeout < 0) timeout = 0;

        struct pollfd pfd = { .fd = g_port_fd, .events = POLLIN };
        int pr = poll(&pfd, 1, (int)timeout);
        if (pr < 0) {
            if (errno == EINTR) continue;
            break;
        }
        if (pr > 0 && (pfd.revents & POLLIN)) {
            ssize_t r = read(g_port_fd, rx + rx_n, sizeof(rx) - rx_n - 1);
            if (r <= 0) {
                /* The port reached EOF or disconnected; reopen it. */
                close(g_port_fd);
                g_port_fd = open_port_blocking();
                rx_n = 0;
                continue;
            }
            rx_n += (size_t)r;
            rx[rx_n] = '\0';

            char *start = rx;
            char *nl;
            while ((nl = strchr(start, '\n')) != NULL) {
                *nl = '\0';
                dispatch_line(start);
                start = nl + 1;
            }
            size_t rem = rx_n - (size_t)(start - rx);
            memmove(rx, start, rem);
            rx_n = rem;
            /* When malformed input fills the buffer without a newline,
             * discard the buffer and log it, so a misbehaving sender can be
             * diagnosed. */
            if (rx_n >= sizeof(rx) - 1) {
                fprintf(stderr,
                        "cfgd: the receive buffer overflowed (%zu bytes); discarding it\n",
                        rx_n);
                rx_n = 0;
            }
        }
        if (now_ms() >= next_push) {
            push_latency();
            poll_mods();
            next_push = now_ms() + LATENCY_PERIOD_MS;
        }
    }

    if (g_port_fd >= 0) close(g_port_fd);
    return 0;
}
