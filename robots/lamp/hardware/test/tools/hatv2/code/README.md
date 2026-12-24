The hardware lead's HAT v2 code (HAT_v2_dev_handoff_dec08, `code/`), unchanged: the files
`../hatv2-setup.sh` uses. `services/install_amp_auto.sh` holds lamp-amp-auto's unit (the TPA3138 amp
unmuted while the ReSpeaker Lite plays, MUTE_AMP on gpiochip0 line 37): the setup does not run it, it
installs `lamp_amp_auto.py` and takes the unit's text from it, with the lamp's own sound cards and the
path of the gpiod stand-in written in. `services/install_fan.sh`
installs lamp-fan (the fan by SoC temperature on pwm5, inverted); `config/udev-90-lamp-hat.rules`
is the servo adapter's /dev/lamp_servo link.
