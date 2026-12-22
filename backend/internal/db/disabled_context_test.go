package db

import "testing"

func TestDisabledContexts(t *testing.T) {
	d := newBindingTestDB(t)
	if err := d.AutoMigrate(&DisabledContext{}); err != nil {
		t.Fatal(err)
	}
	for _, disabled := range []bool{true, true, false, false} {
		if err := d.SetContextDisabled("oidc", disabled); err != nil {
			t.Fatal(err)
		}
		names, err := d.DisabledContexts()
		if err != nil || disabled && (len(names) != 1 || names[0] != "oidc") || !disabled && len(names) != 0 {
			t.Fatal(names, err)
		}
	}
}
