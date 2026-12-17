use std::{
    fs, io,
    os::unix::process::CommandExt,
    process::{self, Command, ExitCode, Stdio},
};

pub fn run(work: &str, output: &str) -> io::Result<ExitCode> {
    // Chromium starts separate sessions. Adopt orphaned browsers so that
    // the server can safely delete the work directory after our exit.
    if unsafe { libc::prctl(libc::PR_SET_CHILD_SUBREAPER, 1, 0, 0, 0) } < 0 {
        return Err(io::Error::last_os_error());
    }
    let mut child = Command::new("node")
        .args(["processing.mjs", work, output])
        .env("HOME", work)
        .env("TMPDIR", work)
        .stdin(Stdio::null())
        .process_group(0)
        .spawn()?;
    let pid = child.id() as i32;
    let completed = wait_for_render(pid);
    // Kill before wait so the group leader's PID cannot be reused.
    unsafe {
        libc::kill(-pid, libc::SIGKILL);
    }
    let status = child.wait()?;
    let children = format!("/proc/self/task/{}/children", process::id());
    loop {
        let pids = fs::read_to_string(&children)?;
        if pids.trim().is_empty() {
            break;
        }
        for pid in pids.split_whitespace() {
            let pid = pid.parse::<i32>().unwrap();
            // Only our own unreaped children are listed here.
            unsafe {
                libc::kill(pid, libc::SIGKILL);
                while libc::waitpid(pid, std::ptr::null_mut(), 0) < 0 {
                    let error = io::Error::last_os_error();
                    if error.kind() != io::ErrorKind::Interrupted {
                        return Err(error);
                    }
                }
            }
        }
    }
    Ok(if completed? {
        ExitCode::from(status.code().unwrap_or(1) as u8)
    } else {
        ExitCode::FAILURE
    })
}

fn wait_for_render(pid: i32) -> io::Result<bool> {
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) } as i32;
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    let handle = unsafe { OwnedFd::from_raw_fd(fd) };
    // The server keeps stdin open until cancellation or timeout.
    let mut fds = [
        libc::pollfd {
            fd: 0,
            events: libc::POLLIN,
            revents: 0,
        },
        libc::pollfd {
            fd: handle.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        },
    ];
    loop {
        if unsafe { libc::poll(fds.as_mut_ptr(), 2, -1) } >= 0 {
            return Ok(fds[0].revents == 0 && fds[1].revents & libc::POLLIN != 0);
        }
        let error = io::Error::last_os_error();
        if error.kind() != io::ErrorKind::Interrupted {
            return Err(error);
        }
    }
}
