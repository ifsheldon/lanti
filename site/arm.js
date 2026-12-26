// On a Windows computer with an Arm processor the button gets the Arm installer, and the link beside it
// the other one. Edge and Chrome say so only when asked, their user agent says x64; Firefox never
// does, and there, as without this script, the link is for Arm.
navigator.userAgentData?.getHighEntropyValues(["architecture"]).then(({ platform, architecture }) => {
  if (platform !== "Windows" || architecture !== "arm") return;
  const get = document.querySelector('.button[href$="-windows-x64.exe"]');
  const other = document.querySelector(".other[data-x64]");
  [get.href, other.href] = [other.href, get.href];
  other.textContent = other.dataset.x64;
}, () => {});
