- **The Linux build starts on Debian 12.** 1.5.0's was built in Swift's Ubuntu 24.04 image and
  needed glibc 2.39, so it stopped at once in `swift:6.4.3-bookworm`, glibc 2.36, the image the
  GitLab examples use. It's now built in Swift's RHEL UBI 9 image and needs glibc 2.34, so it runs
  in every official Swift image: Debian 12, Ubuntu 22.04 and 24.04, Amazon Linux 2023 and UBI 9.
