# The kickstart for Fedora's installer, so that vms/build.py installs the Fedora 45 guest without
# anyone at it (T-170, issue 192). It reaches Anaconda as ks.cfg on a small seed ISO labelled
# OEMDRV, booted from the Everything netinstall ISO with inst.ks, inst.text and
# inst.noninteractive. See https://github.com/rhinstaller/anaconda/tree/main/docs/user-guide and
# https://github.com/pykickstart/pykickstart.
#
# vms/build.py fills in each @NAME@: the first administrator in vms/accounts.toml, the hash of
# its password, the guest's host name and the host's SSH keys. The rest is what the guest was
# first installed with by hand (DevEnvSetup.md, "Making a guest by hand"; its
# /root/anaconda-ks.cfg): English, a US keyboard, Copenhagen, the whole disk laid out as Fedora
# chooses (Btrfs), and Fedora Workstation's packages.

text
lang en_US.UTF-8
keyboard --vckeymap=us --xlayouts='us'
timezone Europe/Copenhagen --utc
network --bootproto=dhcp --hostname=@HOSTNAME@

# The netinstall ISO has no packages: they come from Fedora's mirrors, with the updates, so that
# the guest starts out up to date.
url --mirrorlist="https://mirrors.fedoraproject.org/mirrorlist?repo=fedora-45&arch=x86_64"
repo --name=updates --mirrorlist="https://mirrors.fedoraproject.org/mirrorlist?repo=updates-released-f45&arch=x86_64"

ignoredisk --only-use=vda
clearpart --all --initlabel
autopart

rootpw --lock
user --name=@USER@ --gecos="@NAME@" --groups=wheel --iscrypted --password=@PASSWORD_HASH@
@SSH_KEY_LINES@
services --enabled=sshd

# Boot to the desktop: installing in text mode would otherwise leave the guest at a text login.
xconfig --startxonboot
# GNOME's own first-login setup is turned off for each account by vms/setup.py.
firstboot --disable

%packages
@^workstation-product-environment
%end

# The first administrator's sudo asks for no password, so that vms/setup.py can run over SSH.
%post
echo '@USER@ ALL=(ALL) NOPASSWD:ALL' > /etc/sudoers.d/@USER@
chmod 440 /etc/sudoers.d/@USER@
%end

# vms/build.py waits for the guest to turn off, then starts it from its disk.
poweroff
