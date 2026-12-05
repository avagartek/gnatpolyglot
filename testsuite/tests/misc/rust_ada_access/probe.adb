with Ada.Unchecked_Deallocation;
with GNATpolyglot.Exceptions; use GNATpolyglot.Exceptions;
with System.Address_To_Access_Conversions;

package body Probe is
   use type System.Address;

   type Cell is record
      Value : aliased int;
      Link  : System.Address := System.Null_Address;
   end record;

   package Items is new System.Address_To_Access_Conversions (Cell);
   procedure Free is new Ada.Unchecked_Deallocation (Cell, Items.Object_Pointer);

   Saved : System.Address := System.Null_Address;
   Published : aliased constant Cell := (Value => 83, others => <>);
   Shared : aliased Cell := (Value => 49, others => <>);
   Freed : int := 0;

   function New_Item (Initial : int) return System.Address is
     (Items.To_Address (new Cell'(Value => Initial, others => <>)));

   function New_Linked (Link : System.Address) return System.Address is
     (Items.To_Address (new Cell'(Value => 0, Link => Link)));

   procedure Free_Item (Item : System.Address) is
      Target : Items.Object_Pointer := Items.To_Pointer (Item);
   begin
      Free (Target);
      Freed := Freed + 1;
   end Free_Item;

   function Get_Value (Item : System.Address) return System.Address is
     (Items.To_Pointer (Item).Value'Address);

   function Get_Link (Item : System.Address) return System.Address is
     (Items.To_Pointer (Item).Link);

   procedure Set_Link (Item, Link : System.Address) is
   begin
      Items.To_Pointer (Item).Link := Link;
   end Set_Link;

   procedure Release_Link (Item : System.Address) is
   begin
      Free_Item (Get_Link (Item));
      Set_Link (Item, System.Null_Address);
   end Release_Link;

   function New_Access (Initial : int) return System.Address is (New_Item (Initial));

   function Read (Item : System.Address) return int is
     (if Item = System.Null_Address then -1 else Items.To_Pointer (Item).Value);

   procedure Write (Item : System.Address; Value : int) is
   begin
      Items.To_Pointer (Item).Value := Value;
   end Write;

   function Constant_Item return System.Address is (Published'Address);

   procedure Retain (Item : System.Address) is
   begin
      Saved := Item;
   end Retain;

   function Retained return System.Address is (Saved);

   procedure Release is
   begin
      Free_Item (Saved);
      Saved := System.Null_Address;
   end Release;

   function Release_Count return int is (Freed);

   procedure Update (Slot : access System.Address; Action : int) is
   begin
      case Action is
         when 0 => Slot.all := System.Null_Address;
         when 1 => Slot.all := Shared'Address;
         when 2 => null;
         when others => raise Constraint_Error with "access update failed";
      end case;
   exception
      when E : others =>
         Raise_Exception (E, Identify_Standard_Exception'Access);
   end Update;

   function Array_Echo (Value : Polyglot_Array) return Polyglot_Array is (Value);

   procedure Clear_Array (Slot : access Polyglot_Array) is
   begin
      Slot.all := (1, 0, System.Null_Address);
   end Clear_Array;

   function String_Echo (Value : Polyglot_Array) return Polyglot_Array is (Value);
end Probe;
