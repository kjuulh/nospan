package nospan

import "os"

// failureLocked is the failure message without this process's argument
// values or home directory, scrubbed. Computed at the end, once the
// command path and recorded flag values are known. s.mu must be held.
func (s *state) failureLocked() string {
	if s.failure == "" {
		return ""
	}
	argv := s.argv
	if argv == nil {
		argv = os.Args
	}
	home, _ := os.UserHomeDir()
	return statusMessage(argv, s.path, s.recorded, home, s.failure)
}
