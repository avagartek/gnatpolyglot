with Interfaces.C; use Interfaces.C;
with System;

package Probe is
   Bad_Input : exception;

   procedure Run (Code : int)
     with Export, Convention => C, External_Name => "probe_run";
   function Value (Code : int) return int
     with Export, Convention => C, External_Name => "probe_value";
   function State (Code : int) return int
     with Export, Convention => C, External_Name => "probe_state";
   function Invert (Flag : int) return int
     with Export, Convention => C, External_Name => "probe_invert";

   function Make_Item (Initial : int) return System.Address
     with Export, Convention => C, External_Name => "probe_make_item";
   function Copy_Item (Self : System.Address) return System.Address
     with Export, Convention => C, External_Name => "probe_copy_item";
   function Get_Value (Self : System.Address) return System.Address
     with Export, Convention => C, External_Name => "probe_get_value";
   procedure Free_Item (Self : System.Address)
     with Export, Convention => C, External_Name => "probe_free_item";

   function Has_Pending return int
     with Export, Convention => C, External_Name => "probe_has_pending";
end Probe;
